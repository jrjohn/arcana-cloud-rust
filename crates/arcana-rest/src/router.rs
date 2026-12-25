//! Main application router.

use crate::{
    controllers::{auth_controller, health_controller, jobs_controller, plugin_controller, user_controller},
    middleware::{auth_middleware, logging_middleware, rate_limited, AuthMiddlewareState},
    openapi::ApiDoc,
    state::AppState,
};
use arcana_config::{RateLimitConfig, ServerConfig};
use arcana_resilience::RateLimiter;
use arcana_security::TokenProviderInterface;
use arcana_service::{AuthService, PluginService, UserService};
use axum::{
    middleware,
    routing::get,
    Router,
};
use shaku::{HasComponent, Module};
use std::sync::Arc;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing::info;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

/// Creates the main application router from a Shaku module.
///
/// This is the preferred way to create the router, using Shaku for dependency injection.
/// The module must provide `UserService`, `AuthService`, and `TokenProviderInterface` components.
/// `plugins` is the started plugin service, or `None` when plugins are disabled.
pub fn create_router<M>(
    module: &M,
    server_config: &ServerConfig,
    rate_limit: &RateLimitConfig,
    plugins: Option<Arc<dyn PluginService>>,
) -> Router
where
    M: Module
        + HasComponent<dyn UserService>
        + HasComponent<dyn AuthService>
        + HasComponent<dyn TokenProviderInterface>,
{
    // Get token provider from module for auth middleware
    let token_provider: Arc<dyn TokenProviderInterface> = module.resolve();
    let auth_state = AuthMiddlewareState::new(token_provider);

    // Create app state by resolving services from module
    let state = AppState::from_module(module).with_plugins(plugins);

    // Features with their own state. `tools/new-feature.sh` adds one line below per feature.
    let features = Router::new();

    build_router(state, auth_state, server_config, RateLimiter::from_config(rate_limit), features)
}

/// Assembles the application router from already-resolved state.
///
/// `limiter` guards `/api/v1/*` (answering `429` when exhausted); health
/// probes, Swagger and `/` are never limited. `None` disables limiting.
/// `features` holds further `/api/v1` routes; the same limit and auth
/// middleware apply to them.
pub fn build_router(
    state: AppState,
    auth_state: AuthMiddlewareState,
    server_config: &ServerConfig,
    limiter: Option<RateLimiter>,
    features: Router<AppState>,
) -> Router {
    // Create CORS layer
    let cors = create_cors_layer(server_config);

    // Build the API router with authentication
    let api_router = Router::new()
        .nest("/auth", auth_controller::router())
        .nest("/users", user_controller::router())
        .nest("/jobs", jobs_controller::router())
        .nest("/plugins", plugin_controller::router())
        .merge(features)
        .layer(middleware::from_fn_with_state(auth_state, auth_middleware))
        .with_state(state);
    // Outermost on the API: a flood is refused before any auth work.
    let api_router = rate_limited(api_router, limiter);

    let router = Router::new()
        // Health endpoints (no auth required)
        .merge(health_controller::router())
        // API v1
        .nest("/api/v1", api_router)
        // Swagger UI and OpenAPI spec
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Root endpoint
        .route("/", get(root))
        // Add middleware layers
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn(logging_middleware));

    info!("Router created with REST endpoints and Swagger UI at /swagger-ui");
    router
}

/// Creates a CORS layer based on server configuration.
fn create_cors_layer(server_config: &ServerConfig) -> CorsLayer {
    if server_config.cors_enabled {
        if server_config.cors_origins.contains(&"*".to_string()) {
            CorsLayer::permissive()
        } else {
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any)
        }
    } else {
        CorsLayer::new()
    }
}

/// Root endpoint handler.
async fn root() -> &'static str {
    "Arcana Cloud Rust API v1"
}
