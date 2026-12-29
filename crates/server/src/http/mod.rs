pub mod error;
pub mod routes;

use crate::http::error::{ApiErrorBody, ApiErrorResponse};
use crate::http::routes::health::{healthz, metrics, HealthResponse};
use crate::web_embed;
use axum::routing::get;
use axum::{Json, Router};
use master_platform_application::health::CheckHealth;
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;

#[derive(Clone)]
pub struct AppState {
    pub check_health: Arc<CheckHealth>,
    pub public_url: String,
    pub dev_sandbox: bool,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Платформа мастеров API",
        version = "0.1.0",
        description = "Версионированное REST API платформы инструментов для частных мастеров"
    ),
    paths(
        routes::health::healthz
    ),
    components(schemas(HealthResponse, ApiErrorResponse, ApiErrorBody))
)]
pub struct ApiDoc;

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/metrics", get(metrics))
        .route("/api/v1/openapi.json", get(openapi_json))
        .fallback(web_embed::static_or_spa)
        .layer(RequestBodyLimitLayer::new(15 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
