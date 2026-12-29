use crate::{DomainError, MasterId, UserId};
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

/// Порт определения идентификатора мастера для экстрактора `MasterScope` (изоляция `WHERE master_id = $1`).
#[async_trait]
pub trait MasterLookupPort: Send + Sync {
    async fn find_master_id_by_user(&self, user_id: UserId) -> Result<Option<MasterId>, DomainError>;
}
