use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use master_platform_domain::DomainError;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorResponse {
    pub error: ApiErrorBody,
}

pub struct ApiError(pub DomainError);

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        Self(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, client_message) = match &self.0 {
            DomainError::Unauthorized(_) => (StatusCode::UNAUTHORIZED, self.0.to_string()),
            DomainError::NotFound(_) => (StatusCode::NOT_FOUND, self.0.to_string()),
            DomainError::Forbidden(_) => (StatusCode::FORBIDDEN, self.0.to_string()),
            DomainError::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, self.0.to_string()),
            DomainError::Conflict(_) => (StatusCode::CONFLICT, self.0.to_string()),
            DomainError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, self.0.to_string()),
            DomainError::ServiceUnavailable(details) => {
                tracing::warn!(error = %details, "service unavailable");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Сервис временно недоступен".to_string(),
                )
            }
            DomainError::Internal(details) => {
                tracing::error!(error = %details, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Внутренняя ошибка сервиса".to_string(),
                )
            }
        };
        let body = ApiErrorResponse {
            error: ApiErrorBody {
                code: self.0.code().to_string(),
                message: client_message,
            },
        };
        (status, Json(body)).into_response()
    }
}
