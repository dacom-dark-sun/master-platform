use crate::DomainError;
use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseHealth {
    Ok,
    NotConfigured,
}

#[async_trait]
pub trait HealthCheckPort: Send + Sync {
    async fn check_database(&self) -> Result<DatabaseHealth, DomainError>;
}
