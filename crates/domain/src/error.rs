use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("Требуется авторизация: {0}")]
    Unauthorized(String),

    #[error("Ресурс не найден: {0}")]
    NotFound(String),

    #[error("Недостаточно прав: {0}")]
    Forbidden(String),

    #[error("Ошибка проверки данных: {0}")]
    Validation(String),

    #[error("Конфликт состояния: {0}")]
    Conflict(String),

    #[error("Слишком много запросов")]
    RateLimited,

    #[error("Сервис временно недоступен: {0}")]
    ServiceUnavailable(String),

    #[error("Внутренняя ошибка сервиса")]
    Internal(String),
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::Validation(_) => "VALIDATION_ERROR",
            Self::Conflict(_) => "CONFLICT",
            Self::RateLimited => "RATE_LIMITED",
            Self::ServiceUnavailable(_) => "SERVICE_UNAVAILABLE",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}
