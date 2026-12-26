//! Configuration validation module.
//!
//! Provides comprehensive validation for all configuration values,
//! failing fast on invalid configuration rather than at runtime.

use crate::AppConfig;
use std::fmt;
use std::fmt::Write as _;
use url::Url;

/// Configuration validation error variants.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValidationError {
    /// JWT secret is too short (minimum 32 characters for security).
    JwtSecretTooShort { actual: usize, minimum: usize },
    /// JWT secret is an example value from this repository or an unexpanded variable.
    JwtSecretIsExample,
    /// Port number is invalid (must be 1-65535).
    InvalidPort { name: String, value: u16 },
    /// REST and gRPC ports conflict.
    PortConflict { rest: u16, grpc: u16 },
    /// Pool size configuration is invalid (min must be <= max).
    InvalidPoolSize { min: u32, max: u32 },
    /// Pool size exceeds maximum allowed.
    PoolSizeTooLarge { value: u32, maximum: u32 },
    /// URL format is invalid.
    InvalidUrl { url_type: String, message: String },
    /// TLS certificate path required when TLS is enabled.
    MissingTlsCert,
    /// TLS key path required when TLS is enabled.
    MissingTlsKey,
    /// Sampling ratio must be between 0.0 and 1.0.
    InvalidSamplingRatio { value: f64 },
    /// Timeout value must be positive.
    NonPositiveTimeout { name: String, value: u64 },
    /// Password hash cost is invalid.
    InvalidHashCost { value: u32, minimum: u32, maximum: u32 },
    /// Log level is invalid.
    InvalidLogLevel { value: String },
    /// Plugin settings that cannot work or would silently weaken the sandbox.
    InvalidPluginConfig { reason: String },
    /// Service URL required for layered deployment.
    MissingServiceUrl,
    /// Repository URL required for layered deployment.
    MissingRepositoryUrl,
    /// A single layer was selected but the mode runs every layer in-process.
    LayerIgnoredByMonolithicMode { layer: String },
}

impl fmt::Display for ConfigValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::JwtSecretTooShort { actual: 0, minimum } => {
                write!(
                    f,
                    "JWT secret is required: set ARCANA_SECURITY__JWT_SECRET (minimum {minimum} characters, e.g. openssl rand -hex 32)"
                )
            }
            Self::JwtSecretTooShort { actual, minimum } => {
                write!(
                    f,
                    "JWT secret too short: {actual} characters (minimum {minimum})"
                )
            }
            Self::JwtSecretIsExample => {
                write!(
                    f,
                    "JWT secret is an example value: set ARCANA_SECURITY__JWT_SECRET to a random one (openssl rand -hex 32)"
                )
            }
            Self::InvalidPort { name, value } => {
                write!(f, "Invalid port for {name}: {value} (must be 1-65535)")
            }
            Self::PortConflict { rest, grpc } => {
                write!(
                    f,
                    "REST port ({rest}) and gRPC port ({grpc}) cannot be the same"
                )
            }
            Self::InvalidPoolSize { min, max } => {
                write!(
                    f,
                    "Invalid pool size: min ({min}) cannot be greater than max ({max})"
                )
            }
            Self::PoolSizeTooLarge { value, maximum } => {
                write!(
                    f,
                    "Pool size {value} exceeds maximum allowed ({maximum})"
                )
            }
            Self::InvalidUrl { url_type, message } => {
                write!(f, "Invalid {url_type} URL: {message}")
            }
            Self::MissingTlsCert => {
                write!(f, "TLS certificate path required when gRPC TLS is enabled")
            }
            Self::MissingTlsKey => {
                write!(f, "TLS key path required when gRPC TLS is enabled")
            }
            Self::InvalidSamplingRatio { value } => {
                write!(
                    f,
                    "Invalid sampling ratio: {value} (must be between 0.0 and 1.0)"
                )
            }
            Self::NonPositiveTimeout { name, value } => {
                write!(f, "Timeout '{name}' must be positive, got {value}")
            }
            Self::InvalidHashCost { value, minimum, maximum } => {
                write!(
                    f,
                    "Invalid password hash cost: {value} (must be between {minimum} and {maximum})"
                )
            }
            Self::InvalidLogLevel { value } => {
                write!(
                    f,
                    "Invalid log level: '{value}' (valid: trace, debug, info, warn, error)"
                )
            }
            Self::InvalidPluginConfig { reason } => write!(f, "Invalid plugin configuration: {reason}"),
            Self::MissingServiceUrl => {
                write!(f, "Service URL required for controller layer in layered deployment")
            }
            Self::MissingRepositoryUrl => {
                write!(f, "Repository URL required for service layer in layered deployment")
            }
            Self::LayerIgnoredByMonolithicMode { layer } => {
                write!(
                    f,
                    "deployment.layer is '{layer}' but deployment.mode is 'monolithic', \
                     which runs every layer in one process and ignores the layer -- \
                     set mode to layeredgrpc/kubernetesgrpc, or layer to 'all'"
                )
            }
        }
    }
}

impl std::error::Error for ConfigValidationError {}

/// Result of configuration validation containing all errors found.
#[derive(Debug)]
pub struct ValidationResult {
    errors: Vec<ConfigValidationError>,
}

impl ValidationResult {
    /// Creates a new validation result.
    fn new() -> Self {
        Self { errors: Vec::new() }
    }

    /// Adds an error to the result.
    fn add_error(&mut self, error: ConfigValidationError) {
        self.errors.push(error);
    }

    /// Returns true if validation passed (no errors).
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    /// Returns the validation errors.
    #[must_use]
    pub fn errors(&self) -> &[ConfigValidationError] {
        &self.errors
    }

    /// Converts to Result, returning Err with all errors if any exist.
    ///
    /// # Errors
    ///
    /// Returns `Err` carrying every collected [`ConfigValidationError`] when at
    /// least one error was recorded.
    pub fn into_result(self) -> Result<(), Vec<ConfigValidationError>> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors)
        }
    }
}

/// Configuration validator.
pub struct ConfigValidator;

impl ConfigValidator {
    /// Minimum JWT secret length for security.
    const MIN_JWT_SECRET_LENGTH: usize = 32;
    /// Parts of the example values this repository has published.
    const EXAMPLE_SECRET_MARKERS: &'static [&'static str] = &[
        "${",
        "change-me",
        "changeme",
        "change-this",
        "change-in-production",
        "secret-key",
        "your-256-bit",
    ];
    /// Maximum connection pool size.
    const MAX_POOL_SIZE: u32 = 1000;
    /// Minimum Argon2 hash cost.
    const MIN_HASH_COST: u32 = 4;
    /// Maximum Argon2 hash cost.
    const MAX_HASH_COST: u32 = 31;
    /// Valid log levels.
    const VALID_LOG_LEVELS: &'static [&'static str] = &["trace", "debug", "info", "warn", "error"];

    /// Validates the entire application configuration.
    ///
    /// Returns Ok(()) if valid, or Err with all validation errors found.
    ///
    /// # Errors
    ///
    /// Returns `Err` with every [`ConfigValidationError`] found across the server,
    /// Redis, observability, deployment, SSR and plugin sections, plus the
    /// security and database sections for non-job deployment roles.
    pub fn validate(config: &AppConfig) -> Result<(), Vec<ConfigValidationError>> {
        let mut result = ValidationResult::new();

        Self::validate_server(&config.server, &mut result);
        Self::validate_redis(&config.redis, &mut result);
        Self::validate_observability(&config.observability, &mut result);
        Self::validate_deployment(&config.deployment, &mut result);
        Self::validate_ssr(&config.ssr, &mut result);
        Self::validate_plugins(&config.plugins, &mut result);

        // Background job roles issue no tokens and open no database pool.
        // Demanding a JWT secret and a database URL from them would force a
        // deployment to hand a worker credentials it has no use for, purely to
        // satisfy a check -- so these apply only to roles that use them.
        if !config.deployment.layer.is_job_role() {
            Self::validate_security(&config.security, &mut result);
            Self::validate_database(&config.database, &mut result);
        }

        result.into_result()
    }

    /// Validates security configuration.
    fn validate_security(config: &crate::SecurityConfig, result: &mut ValidationResult) {
        // JWT secret length
        if config.jwt_secret.len() < Self::MIN_JWT_SECRET_LENGTH {
            result.add_error(ConfigValidationError::JwtSecretTooShort {
                actual: config.jwt_secret.len(),
                minimum: Self::MIN_JWT_SECRET_LENGTH,
            });
        }

        // Example values are public, so they never sign tokens in any environment
        let lowered = config.jwt_secret.to_lowercase();
        if Self::EXAMPLE_SECRET_MARKERS.iter().any(|marker| lowered.contains(marker)) {
            result.add_error(ConfigValidationError::JwtSecretIsExample);
        }

        // TLS configuration consistency
        if config.grpc_tls_enabled {
            if config.tls_cert_path.is_none() {
                result.add_error(ConfigValidationError::MissingTlsCert);
            }
            if config.tls_key_path.is_none() {
                result.add_error(ConfigValidationError::MissingTlsKey);
            }
        }

        // Password hash cost
        if config.password_hash_cost < Self::MIN_HASH_COST
            || config.password_hash_cost > Self::MAX_HASH_COST
        {
            result.add_error(ConfigValidationError::InvalidHashCost {
                value: config.password_hash_cost,
                minimum: Self::MIN_HASH_COST,
                maximum: Self::MAX_HASH_COST,
            });
        }

        // Token expiration times
        if config.jwt_access_expiration_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "jwt_access_expiration_secs".to_string(),
                value: 0,
            });
        }
        if config.jwt_refresh_expiration_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "jwt_refresh_expiration_secs".to_string(),
                value: 0,
            });
        }
    }

    /// Validates server configuration.
    fn validate_server(config: &crate::ServerConfig, result: &mut ValidationResult) {
        // Port validation (0 is invalid for binding)
        if config.rest_port == 0 {
            result.add_error(ConfigValidationError::InvalidPort {
                name: "rest_port".to_string(),
                value: config.rest_port,
            });
        }
        if config.grpc_port == 0 {
            result.add_error(ConfigValidationError::InvalidPort {
                name: "grpc_port".to_string(),
                value: config.grpc_port,
            });
        }

        // Port conflict (same host)
        if config.rest_host == config.grpc_host && config.rest_port == config.grpc_port {
            result.add_error(ConfigValidationError::PortConflict {
                rest: config.rest_port,
                grpc: config.grpc_port,
            });
        }

        // Request timeout
        if config.request_timeout_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "request_timeout_secs".to_string(),
                value: 0,
            });
        }
    }

    /// Validates database configuration.
    fn validate_database(config: &crate::DatabaseConfig, result: &mut ValidationResult) {
        // URL format validation
        if config.url.is_empty() {
            result.add_error(ConfigValidationError::InvalidUrl {
                url_type: "database".to_string(),
                message: "URL cannot be empty".to_string(),
            });
        } else if !config.url.starts_with("mysql://")
            && !config.url.starts_with("postgres://")
            && !config.url.starts_with("postgresql://")
            && !config.url.starts_with("sqlite://")
        {
            result.add_error(ConfigValidationError::InvalidUrl {
                url_type: "database".to_string(),
                message: "URL must start with mysql://, postgres://, postgresql://, or sqlite://".to_string(),
            });
        }

        // Pool size validation
        if config.min_connections > config.max_connections {
            result.add_error(ConfigValidationError::InvalidPoolSize {
                min: config.min_connections,
                max: config.max_connections,
            });
        }
        if config.max_connections > Self::MAX_POOL_SIZE {
            result.add_error(ConfigValidationError::PoolSizeTooLarge {
                value: config.max_connections,
                maximum: Self::MAX_POOL_SIZE,
            });
        }

        // Timeouts
        if config.connect_timeout_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "database.connect_timeout_secs".to_string(),
                value: 0,
            });
        }
        if config.idle_timeout_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "database.idle_timeout_secs".to_string(),
                value: 0,
            });
        }
    }

    /// Validates Redis configuration.
    fn validate_redis(config: &crate::RedisConfig, result: &mut ValidationResult) {
        if !config.enabled {
            return;
        }

        // URL format validation
        if !config.url.starts_with("redis://") && !config.url.starts_with("rediss://") {
            result.add_error(ConfigValidationError::InvalidUrl {
                url_type: "redis".to_string(),
                message: "URL must start with redis:// or rediss://".to_string(),
            });
        }

        // Pool size
        if config.pool_size > Self::MAX_POOL_SIZE {
            result.add_error(ConfigValidationError::PoolSizeTooLarge {
                value: config.pool_size,
                maximum: Self::MAX_POOL_SIZE,
            });
        }
    }

    /// Validates observability configuration.
    fn validate_observability(config: &crate::ObservabilityConfig, result: &mut ValidationResult) {
        // Log level
        let level = config.log_level.to_lowercase();
        if !Self::VALID_LOG_LEVELS.contains(&level.as_str()) {
            result.add_error(ConfigValidationError::InvalidLogLevel {
                value: config.log_level.clone(),
            });
        }

        // Sampling ratio
        if !(0.0..=1.0).contains(&config.sampling_ratio) {
            result.add_error(ConfigValidationError::InvalidSamplingRatio {
                value: config.sampling_ratio,
            });
        }

        // OTLP endpoint URL validation (if specified)
        if let Some(ref endpoint) = config.otlp_endpoint {
            if Url::parse(endpoint).is_err() {
                result.add_error(ConfigValidationError::InvalidUrl {
                    url_type: "otlp_endpoint".to_string(),
                    message: format!("Invalid URL format: {endpoint}"),
                });
            }
        }
    }

    /// Validates deployment configuration.
    fn validate_deployment(config: &crate::DeploymentConfig, result: &mut ValidationResult) {
        // Job roles are mode-independent: they never take part in the layer
        // chain, so neither check below applies to them.
        if config.layer.is_job_role() {
            return;
        }

        if config.mode.is_monolithic() {
            // Monolithic dispatches on mode alone. Asking for a single layer
            // here does not produce that layer -- it silently produces a full
            // in-process stack, which is how a "layered" cluster ends up
            // running five copies of everything.
            if config.layer != crate::DeploymentLayer::All {
                result.add_error(ConfigValidationError::LayerIgnoredByMonolithicMode {
                    layer: config.layer.to_string(),
                });
            }
            return;
        }

        // Kubernetes modes are layered deployments too; `is_layered()` alone
        // covers only the Compose variants and would skip these checks in the
        // one environment where a missing upstream URL is hardest to spot.
        if !config.mode.is_layered() && !config.mode.is_kubernetes() {
            return;
        }

        match config.layer {
            crate::DeploymentLayer::Controller => {
                if config.service_url.is_none() {
                    result.add_error(ConfigValidationError::MissingServiceUrl);
                } else if let Some(ref url) = config.service_url {
                    if Url::parse(url).is_err() {
                        result.add_error(ConfigValidationError::InvalidUrl {
                            url_type: "service_url".to_string(),
                            message: format!("Invalid URL format: {url}"),
                        });
                    }
                }
            }
            crate::DeploymentLayer::Service => {
                if config.repository_url.is_none() {
                    result.add_error(ConfigValidationError::MissingRepositoryUrl);
                } else if let Some(ref url) = config.repository_url {
                    if Url::parse(url).is_err() {
                        result.add_error(ConfigValidationError::InvalidUrl {
                            url_type: "repository_url".to_string(),
                            message: format!("Invalid URL format: {url}"),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// Validates SSR configuration.
    fn validate_ssr(config: &crate::SsrConfig, result: &mut ValidationResult) {
        if !config.enabled {
            return;
        }

        if config.render_timeout_ms == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "ssr.render_timeout_ms".to_string(),
                value: 0,
            });
        }

        if config.cache_enabled && config.cache_ttl_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "ssr.cache_ttl_secs".to_string(),
                value: 0,
            });
        }
    }

    /// Validates plugin configuration.
    fn validate_plugins(config: &crate::PluginConfig, result: &mut ValidationResult) {
        if !config.enabled {
            return;
        }

        if config.execution_timeout_secs == 0 {
            result.add_error(ConfigValidationError::NonPositiveTimeout {
                name: "plugins.execution_timeout_secs".to_string(),
                value: 0,
            });
        }

        let mut invalid = |reason: &str| {
            result.add_error(ConfigValidationError::InvalidPluginConfig { reason: reason.to_string() });
        };
        if config.fuel_per_call == 0 {
            invalid("plugins.fuel_per_call must be positive");
        }
        if config.max_concurrent_calls == 0 {
            invalid("plugins.max_concurrent_calls must be positive");
        }
        if config.verify_signatures && config.trusted_keys.is_empty() {
            invalid(
                "plugins.verify_signatures needs at least one key in plugins.trusted_keys \
                 (set verify_signatures = false only if everyone who can write to \
                 plugins.directory may run code in the server)",
            );
        }
    }
}

/// Formats validation errors for display.
#[must_use]
pub fn format_validation_errors(errors: &[ConfigValidationError]) -> String {
    let mut output = String::from("Configuration validation failed:\n");
    for (i, error) in errors.iter().enumerate() {
        let _ = writeln!(output, "  {}. {}", i + 1, error);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeploymentLayer;

    fn valid_config() -> AppConfig {
        let mut config = AppConfig::default();
        config.security.jwt_secret = "a".repeat(32); // Valid length // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
        // DATABASE_URL env var may not be set in test env; provide a valid URL
        config.database.url = "mysql://user:pass@localhost:3306/testdb".to_string();
        config
    }

    #[test]
    fn test_valid_config_passes() {
        let config = valid_config();
        assert!(ConfigValidator::validate(&config).is_ok());
    }

    #[test]
    fn test_jwt_secret_too_short() {
        let mut config = valid_config();
        config.security.jwt_secret = "short".to_string(); // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::JwtSecretTooShort { .. }
        )));
    }

    #[test]
    fn test_published_jwt_secrets_are_refused_without_printing_them() {
        // Every example value this repository has ever shipped.
        for value in [
            "change-me-in-production-use-strong-random-key",
            "CHANGE-ME-in-production-use-strong-random-key",
            "your-super-secret-jwt-key-change-in-production",
            "ci-secret-key-minimum-32-characters-for-testing",
            "your-256-bit-secret",
            "${JWT_SECRET}",
        ] {
            for environment in ["development", "production", "staging"] {
                let mut config = valid_config();
                config.app.environment = environment.to_string();
                config.security.jwt_secret = value.to_string();

                let errors = ConfigValidator::validate(&config).unwrap_err();
                assert!(errors.contains(&ConfigValidationError::JwtSecretIsExample));
                assert!(!format_validation_errors(&errors).contains(value));
            }
        }
    }

    #[test]
    fn test_jwt_secret_length_limit() {
        for (length, expected) in [
            (
                0,
                Some("JWT secret is required: set ARCANA_SECURITY__JWT_SECRET"),
            ),
            (31, Some("JWT secret too short: 31 characters")),
            (32, None),
        ] {
            let mut config = valid_config();
            let value: String = std::iter::repeat_n('a', length).collect();
            config.security.jwt_secret = value;

            let message = ConfigValidator::validate(&config)
                .err()
                .map(|errors| format_validation_errors(&errors));
            match expected {
                Some(text) => assert!(message.unwrap().contains(text), "{length} characters"),
                None => assert_eq!(message, None),
            }
        }
    }

    #[test]
    fn test_invalid_port() {
        let mut config = valid_config();
        config.server.rest_port = 0;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidPort { name, .. } if name == "rest_port"
        )));
    }

    #[test]
    fn test_port_conflict() {
        let mut config = valid_config();
        config.server.rest_port = 8080;
        config.server.grpc_port = 8080;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::PortConflict { .. }
        )));
    }

    #[test]
    fn test_monolithic_mode_rejects_a_single_layer() {
        // The combination is not a smaller deployment -- it is a full stack
        // wearing the wrong label, and nothing else in the system says so.
        let mut config = valid_config();
        config.deployment.mode = crate::DeploymentMode::Monolithic;

        for layer in [
            DeploymentLayer::Controller,
            DeploymentLayer::Service,
            DeploymentLayer::Repository,
        ] {
            config.deployment.layer = layer;
            assert!(
                ConfigValidator::validate(&config).is_err(),
                "monolithic + {layer} must be rejected"
            );
        }

        config.deployment.layer = DeploymentLayer::All;
        assert!(ConfigValidator::validate(&config).is_ok());
    }

    #[test]
    fn test_monolithic_mode_still_allows_job_roles() {
        // A worker pod is mode-independent; it is not a layer in the chain.
        let mut config = valid_config();
        config.deployment.mode = crate::DeploymentMode::Monolithic;
        for layer in [DeploymentLayer::Worker, DeploymentLayer::Scheduler] {
            config.deployment.layer = layer;
            assert!(
                ConfigValidator::validate(&config).is_ok(),
                "monolithic + {layer} should be allowed"
            );
        }
    }

    #[test]
    fn test_kubernetes_mode_requires_upstream_urls() {
        // Same requirement as the Compose modes: a controller with no service
        // URL cannot serve a single request.
        let mut config = valid_config();
        config.deployment.mode = crate::DeploymentMode::KubernetesGrpc;
        config.deployment.layer = DeploymentLayer::Controller;
        config.deployment.service_url = None;
        assert!(ConfigValidator::validate(&config).is_err());

        config.deployment.service_url = Some("http://arcana-service:9090".to_string());
        assert!(ConfigValidator::validate(&config).is_ok());
    }

    #[test]
    fn test_job_roles_need_no_jwt_secret_or_database() {
        // A worker pod mounts neither secret; requiring them would only mean
        // granting credentials that the role never uses.
        let mut config = AppConfig::default();
        config.security.jwt_secret = "too-short".to_string(); // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
        config.database.url = String::new();

        for layer in [DeploymentLayer::Worker, DeploymentLayer::Scheduler] {
            config.deployment.layer = layer;
            assert!(
                ConfigValidator::validate(&config).is_ok(),
                "{layer} should validate without JWT/database settings"
            );
        }
    }

    #[test]
    fn test_api_roles_still_require_a_jwt_secret() {
        // The same relaxation must not leak into a role that signs tokens.
        let mut config = AppConfig::default();
        config.security.jwt_secret = "too-short".to_string(); // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01

        for layer in [
            DeploymentLayer::All,
            DeploymentLayer::Controller,
            DeploymentLayer::Service,
            DeploymentLayer::Repository,
        ] {
            config.deployment.layer = layer;
            assert!(
                ConfigValidator::validate(&config).is_err(),
                "{layer} must still reject a short JWT secret"
            );
        }
    }

    #[test]
    fn test_invalid_pool_size() {
        let mut config = valid_config();
        config.database.min_connections = 100;
        config.database.max_connections = 10;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidPoolSize { .. }
        )));
    }

    #[test]
    fn test_pool_size_too_large() {
        let mut config = valid_config();
        config.database.max_connections = 2000;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::PoolSizeTooLarge { .. }
        )));
    }

    #[test]
    fn test_invalid_database_url() {
        let mut config = valid_config();
        config.database.url = "invalid-url".to_string();

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidUrl { url_type, .. } if url_type == "database"
        )));
    }

    #[test]
    fn test_invalid_redis_url() {
        let mut config = valid_config();
        config.redis.enabled = true;
        config.redis.url = "http://localhost:6379".to_string();

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidUrl { url_type, .. } if url_type == "redis"
        )));
    }

    #[test]
    fn test_tls_enabled_without_cert() {
        let mut config = valid_config();
        config.security.grpc_tls_enabled = true;
        config.security.tls_cert_path = None;
        config.security.tls_key_path = Some("/path/to/key".to_string());

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::MissingTlsCert
        )));
    }

    #[test]
    fn test_tls_enabled_without_key() {
        let mut config = valid_config();
        config.security.grpc_tls_enabled = true;
        config.security.tls_cert_path = Some("/path/to/cert".to_string());
        config.security.tls_key_path = None;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::MissingTlsKey
        )));
    }

    #[test]
    fn test_invalid_sampling_ratio() {
        let mut config = valid_config();
        config.observability.sampling_ratio = 1.5;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidSamplingRatio { .. }
        )));
    }

    #[test]
    fn test_invalid_log_level() {
        let mut config = valid_config();
        config.observability.log_level = "invalid".to_string();

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidLogLevel { .. }
        )));
    }

    #[test]
    fn test_invalid_hash_cost() {
        let mut config = valid_config();
        config.security.password_hash_cost = 2;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|e| matches!(
            e,
            ConfigValidationError::InvalidHashCost { .. }
        )));
    }

    #[test]
    fn test_multiple_errors() {
        let mut config = valid_config();
        config.security.jwt_secret = "short".to_string(); // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
        config.server.rest_port = 0;
        config.database.min_connections = 100;
        config.database.max_connections = 10;

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        let errors = result.unwrap_err();
        assert!(errors.len() >= 3);
    }

    #[test]
    fn test_format_validation_errors() {
        let errors = vec![
            ConfigValidationError::JwtSecretTooShort {
                actual: 10,
                minimum: 32,
            },
            ConfigValidationError::InvalidPort {
                name: "rest_port".to_string(),
                value: 0,
            },
        ];

        let output = format_validation_errors(&errors);
        assert!(output.contains("JWT secret too short"));
        assert!(output.contains("Invalid port"));
    }

    #[test]
    fn enabled_plugins_need_a_trusted_key_and_usable_limits() {
        let plugin_errors = |change: fn(&mut crate::PluginConfig)| {
            let mut config = valid_config();
            config.plugins.enabled = true;
            config.plugins.trusted_keys = vec!["ab".repeat(32)];
            change(&mut config.plugins);
            ConfigValidator::validate(&config)
                .err()
                .map(|errors| format_validation_errors(&errors))
                .unwrap_or_default()
        };

        assert_eq!(plugin_errors(|_| {}), "");
        assert_eq!(plugin_errors(|p| *p = crate::PluginConfig::default()), "", "disabled by default");
        assert!(plugin_errors(|p| p.trusted_keys.clear()).contains("plugins.trusted_keys"));
        assert!(plugin_errors(|p| p.fuel_per_call = 0).contains("plugins.fuel_per_call"));
        assert!(plugin_errors(|p| p.max_concurrent_calls = 0).contains("plugins.max_concurrent_calls"));
        assert!(plugin_errors(|p| p.execution_timeout_secs = 0).contains("plugins.execution_timeout_secs"));
        // Turning verification off is a decision, so it is allowed.
        assert_eq!(
            plugin_errors(|p| {
                p.trusted_keys.clear();
                p.verify_signatures = false;
            }),
            ""
        );
    }
}
