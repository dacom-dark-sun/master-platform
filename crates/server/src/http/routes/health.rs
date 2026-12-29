use crate::http::error::ApiError;
use crate::http::AppState;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub database: String,
}

#[utoipa::path(
    get,
    path = "/healthz",
    tag = "system",
    responses(
        (status = 200, description = "Сервис готов к работе", body = HealthResponse),
        (status = 503, description = "Сервис или база данных временно недоступны", body = crate::http::error::ApiErrorResponse)
    )
)]
pub async fn healthz(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    let report = state.check_health.execute().await?;
    Ok(Json(HealthResponse {
        status: report.status.to_string(),
        version: report.version.to_string(),
        database: report.database.to_string(),
    }))
}

pub async fn metrics() -> impl IntoResponse {
    let body = format!(
        "# HELP master_platform_up Service liveness indicator\n\
         # TYPE master_platform_up gauge\n\
         master_platform_up 1\n\
         # HELP master_platform_build_info Build version metadata\n\
         # TYPE master_platform_build_info gauge\n\
         master_platform_build_info{{version=\"{}\"}} 1\n",
        env!("CARGO_PKG_VERSION")
    );
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
}
