//! WebAssembly plugin controller.

use crate::{
    extractors::AuthenticatedUser,
    responses::{ok, ApiResult, AppError},
    state::AppState,
};
use arcana_core::{ArcanaError, ErrorResponse, UserRole};
use arcana_security::ClaimsExt;
use arcana_service::{PluginListResponse, PluginResponse, PluginService};
use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde_json::Value;

/// Creates the plugin router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_plugins))
        .route("/{key}/enable", post(enable_plugin))
        .route("/{key}/disable", post(disable_plugin))
        .route("/{key}/invoke/{method}", post(invoke_plugin))
}

fn plugins(state: &AppState) -> Result<&dyn PluginService, AppError> {
    state
        .plugin_service
        .as_deref()
        .ok_or_else(|| AppError(ArcanaError::not_found("Plugin system", "disabled (plugins.enabled = false)")))
}

/// List loaded and refused plugins (admin only).
///
/// # Errors
///
/// Returns an [`AppError`] wrapping `Forbidden` if the caller is below `Admin`,
/// or `NotFound` if the plugin system is disabled.
#[utoipa::path(
    get,
    path = "/plugins",
    tag = "plugins",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Plugins of this process", body = PluginListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden - admin role required", body = ErrorResponse),
        (status = 404, description = "Plugin system disabled", body = ErrorResponse)
    )
)]
pub async fn list_plugins(State(state): State<AppState>, user: AuthenticatedUser) -> ApiResult<PluginListResponse> {
    user.require_role(UserRole::Admin)?;
    ok(plugins(&state)?.list_plugins().await?)
}

/// Start a plugin (admin only).
///
/// # Errors
///
/// Returns an [`AppError`] wrapping `Forbidden` if the caller is below `Admin`,
/// `NotFound` / `PluginNotFound` if the plugin system is disabled or the plugin
/// is not installed, or `PluginExecution` if its start hook fails.
#[utoipa::path(
    post,
    path = "/plugins/{key}/enable",
    tag = "plugins",
    params(("key" = String, Path, description = "Plugin key")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Plugin started", body = PluginResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden - admin role required", body = ErrorResponse),
        (status = 404, description = "Plugin not found or plugin system disabled", body = ErrorResponse),
        (status = 502, description = "Start hook failed", body = ErrorResponse)
    )
)]
pub async fn enable_plugin(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(key): Path<String>,
) -> ApiResult<PluginResponse> {
    user.require_role(UserRole::Admin)?;
    ok(plugins(&state)?.enable_plugin(&key).await?)
}

/// Stop a plugin (admin only).
///
/// # Errors
///
/// Returns an [`AppError`] wrapping `Forbidden` if the caller is below `Admin`,
/// or `NotFound` / `PluginNotFound` if the plugin system is disabled or the
/// plugin is not installed.
#[utoipa::path(
    post,
    path = "/plugins/{key}/disable",
    tag = "plugins",
    params(("key" = String, Path, description = "Plugin key")),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Plugin stopped", body = PluginResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden - admin role required", body = ErrorResponse),
        (status = 404, description = "Plugin not found or plugin system disabled", body = ErrorResponse)
    )
)]
pub async fn disable_plugin(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(key): Path<String>,
) -> ApiResult<PluginResponse> {
    user.require_role(UserRole::Admin)?;
    ok(plugins(&state)?.disable_plugin(&key).await?)
}

/// Call a method of a plugin's service extension (any authenticated user).
///
/// # Errors
///
/// Returns an [`AppError`] wrapping `NotFound` / `PluginNotFound` if the plugin
/// system is disabled or the plugin is not installed, `BusinessRule` if it is
/// stopped or answers with an error, `RateLimitExceeded` if too many calls are
/// running, or `PluginExecution` if it traps or exceeds a limit.
#[utoipa::path(
    post,
    path = "/plugins/{key}/invoke/{method}",
    tag = "plugins",
    params(
        ("key" = String, Path, description = "Plugin key"),
        ("method" = String, Path, description = "Method name, passed to the plugin")
    ),
    request_body = Object,
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The plugin's result", body = Object),
        (status = 400, description = "Plugin stopped, or it answered with an error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Plugin not found or plugin system disabled", body = ErrorResponse),
        (status = 429, description = "Too many plugin calls running", body = ErrorResponse),
        (status = 502, description = "Plugin crashed or exceeded a limit", body = ErrorResponse)
    )
)]
pub async fn invoke_plugin(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Path((key, method)): Path<(String, String)>,
    Json(params): Json<Value>,
) -> ApiResult<Value> {
    ok(plugins(&state)?.invoke_plugin(&key, &method, params).await?)
}
