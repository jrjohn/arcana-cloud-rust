//! One entry point that applies timeout, retry and circuit breaker together.
//!
//! Every outbound call to another tier goes through [`ResilienceExecutor::run`]:
//!
//! ```text
//! circuit breaker ─► retry (exponential backoff, retryable errors only) ─► timeout per attempt ─► call
//! ```
//!
//! * The **circuit breaker** sits outermost and counts one failure per logical
//!   call (after retries are exhausted). While it is open, calls return
//!   [`ArcanaError::CircuitBreakerOpen`] immediately without touching the network.
//! * **Retry** only re-attempts errors that [`is_retryable`] accepts
//!   (database / external service / cache / timeout). A `NotFound` or a
//!   validation error is returned at once.
//! * **Timeout** bounds every single attempt, so a hung downstream turns into
//!   [`ArcanaError::Timeout`] (which is retryable and trips the breaker).

use crate::{CircuitBreaker, CircuitBreakerConfig, CircuitBreakerError, CircuitState, RetryPolicy};
use arcana_core::{ArcanaError, ArcanaResult};
use std::sync::Arc;
use std::time::Duration;

/// Settings for a [`ResilienceExecutor`].
#[derive(Debug, Clone)]
pub struct ResilienceSettings {
    /// Upper bound for a single attempt.
    pub attempt_timeout: Duration,
    /// Retry policy (attempt count and exponential backoff).
    pub retry: RetryPolicy,
    /// Circuit breaker thresholds.
    pub circuit_breaker: CircuitBreakerConfig,
}

impl Default for ResilienceSettings {
    fn default() -> Self {
        Self {
            attempt_timeout: Duration::from_secs(5),
            retry: RetryPolicy::default(),
            circuit_breaker: CircuitBreakerConfig::default(),
        }
    }
}

impl From<&arcana_config::ResilienceConfig> for ResilienceSettings {
    fn from(c: &arcana_config::ResilienceConfig) -> Self {
        Self {
            attempt_timeout: Duration::from_millis(c.attempt_timeout_ms),
            retry: RetryPolicy {
                max_attempts: c.max_attempts,
                initial_delay: Duration::from_millis(c.initial_backoff_ms),
                max_delay: Duration::from_millis(c.max_backoff_ms),
                multiplier: c.backoff_multiplier,
                jitter: c.jitter,
            },
            circuit_breaker: CircuitBreakerConfig {
                failure_threshold: c.failure_threshold,
                success_threshold: c.success_threshold,
                timeout: Duration::from_millis(c.open_duration_ms),
                half_open_requests: c.half_open_requests,
            },
        }
    }
}

/// Whether an error is worth retrying.
///
/// Uses [`ArcanaError::is_retriable`] but never retries
/// [`ArcanaError::CircuitBreakerOpen`]: retrying a fast-fail would only
/// turn it back into a slow failure.
#[must_use]
pub const fn is_retryable(err: &ArcanaError) -> bool {
    err.is_retriable() && !matches!(err, ArcanaError::CircuitBreakerOpen(_))
}

/// Applies circuit breaker + retry + per-attempt timeout to async calls.
#[derive(Clone)]
pub struct ResilienceExecutor {
    breaker: Arc<CircuitBreaker>,
    retry: RetryPolicy,
    attempt_timeout: Duration,
}

impl std::fmt::Debug for ResilienceExecutor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResilienceExecutor")
            .field("breaker", &self.breaker.name())
            .field("state", &self.breaker.state())
            .field("retry", &self.retry)
            .field("attempt_timeout", &self.attempt_timeout)
            .finish()
    }
}

impl Default for ResilienceExecutor {
    fn default() -> Self {
        Self::new("default", ResilienceSettings::default())
    }
}

impl ResilienceExecutor {
    /// Creates an executor whose circuit breaker is called `name`.
    pub fn new(name: impl Into<String>, settings: ResilienceSettings) -> Self {
        Self {
            breaker: Arc::new(CircuitBreaker::new(name, settings.circuit_breaker)),
            retry: settings.retry,
            attempt_timeout: settings.attempt_timeout,
        }
    }

    /// Current state of the circuit breaker.
    #[must_use]
    pub fn circuit_state(&self) -> CircuitState {
        self.breaker.state()
    }

    /// Runs `f` under circuit breaker, retry and timeout.
    ///
    /// `f` is called once per attempt and must build a fresh future each time.
    ///
    /// # Errors
    ///
    /// * [`ArcanaError::CircuitBreakerOpen`] if the breaker is open (no attempt is made);
    /// * [`ArcanaError::Timeout`] if the last attempt exceeded the attempt timeout;
    /// * otherwise the error returned by the last attempt.
    pub async fn run<F, Fut, T>(&self, f: F) -> ArcanaResult<T>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = ArcanaResult<T>>,
    {
        self.run_with(&self.retry, f).await
    }

    /// Like [`run`](Self::run) but makes exactly one attempt: for calls that are
    /// not safe to repeat (e.g. an insert whose first attempt may have landed
    /// before the timeout fired). Circuit breaker and timeout still apply.
    ///
    /// # Errors
    ///
    /// Same as [`run`](Self::run).
    pub async fn run_once<F, Fut, T>(&self, f: F) -> ArcanaResult<T>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = ArcanaResult<T>>,
    {
        let single = RetryPolicy {
            max_attempts: 1,
            ..self.retry.clone()
        };
        self.run_with(&single, f).await
    }

    async fn run_with<F, Fut, T>(&self, retry: &RetryPolicy, mut f: F) -> ArcanaResult<T>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = ArcanaResult<T>>,
    {
        let timeout = self.attempt_timeout;
        let result = self
            .breaker
            .call_when(ArcanaError::should_trip_circuit_breaker, || {
                retry.execute_when(is_retryable, || {
                    let attempt = f();
                    async move {
                        tokio::time::timeout(timeout, attempt).await.unwrap_or_else(|_| {
                            Err(ArcanaError::Timeout(format!(
                                "attempt timed out after {timeout:?}"
                            )))
                        })
                    }
                })
            })
            .await;

        match result {
            Ok(value) => Ok(value),
            Err(CircuitBreakerError::Open(name)) => Err(ArcanaError::CircuitBreakerOpen(name)),
            Err(CircuitBreakerError::Failure(e)) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn fast_settings() -> ResilienceSettings {
        ResilienceSettings {
            attempt_timeout: Duration::from_millis(50),
            retry: RetryPolicy {
                max_attempts: 3,
                initial_delay: Duration::from_millis(1),
                max_delay: Duration::from_millis(5),
                multiplier: 2.0,
                jitter: false,
            },
            circuit_breaker: CircuitBreakerConfig {
                failure_threshold: 2,
                success_threshold: 1,
                timeout: Duration::from_millis(50),
                half_open_requests: 1,
            },
        }
    }

    #[tokio::test]
    async fn non_retryable_error_is_not_retried_and_does_not_trip() {
        let exec = ResilienceExecutor::new("t", fast_settings());
        let calls = AtomicU32::new(0);
        for _ in 0..5 {
            let r: ArcanaResult<()> = exec
                .run(|| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    async { Err(ArcanaError::Validation("bad".into())) }
                })
                .await;
            assert!(matches!(r, Err(ArcanaError::Validation(_))));
        }
        assert_eq!(calls.load(Ordering::SeqCst), 5);
        assert_eq!(exec.circuit_state(), CircuitState::Closed);
    }

    #[tokio::test]
    async fn circuit_breaker_open_is_not_retryable() {
        assert!(!is_retryable(&ArcanaError::CircuitBreakerOpen("x".into())));
        assert!(is_retryable(&ArcanaError::Timeout("x".into())));
        assert!(!is_retryable(&ArcanaError::Validation("x".into())));
    }

    #[test]
    fn settings_follow_config() {
        let cfg = arcana_config::ResilienceConfig {
            attempt_timeout_ms: 1234,
            max_attempts: 7,
            failure_threshold: 9,
            open_duration_ms: 4321,
            ..Default::default()
        };
        let s = ResilienceSettings::from(&cfg);
        assert_eq!(s.attempt_timeout, Duration::from_millis(1234));
        assert_eq!(s.retry.max_attempts, 7);
        assert_eq!(s.circuit_breaker.failure_threshold, 9);
        assert_eq!(s.circuit_breaker.timeout, Duration::from_millis(4321));
    }

    #[tokio::test]
    async fn hung_attempt_becomes_timeout() {
        let mut s = fast_settings();
        s.retry.max_attempts = 1;
        let exec = ResilienceExecutor::new("t", s);
        let r: ArcanaResult<()> = exec
            .run(|| async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                Ok(())
            })
            .await;
        assert!(matches!(r, Err(ArcanaError::Timeout(_))));
    }
}
