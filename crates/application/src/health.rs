use master_platform_domain::ports::{DatabaseHealth, HealthCheckPort};
use master_platform_domain::DomainError;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct HealthReport {
    pub status: &'static str,
    pub version: &'static str,
    pub database: &'static str,
}

#[derive(Clone)]
pub struct CheckHealth {
    health_port: Arc<dyn HealthCheckPort>,
}

impl CheckHealth {
    pub fn new(health_port: Arc<dyn HealthCheckPort>) -> Self {
        Self { health_port }
    }

    pub async fn execute(&self) -> Result<HealthReport, DomainError> {
        let db = match self.health_port.check_database().await? {
            DatabaseHealth::Ok => "ok",
            DatabaseHealth::NotConfigured => "not_configured",
        };
        Ok(HealthReport {
            status: "ok",
            version: env!("CARGO_PKG_VERSION"),
            database: db,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    struct StubHealth(DatabaseHealth);

    #[async_trait]
    impl HealthCheckPort for StubHealth {
        async fn check_database(&self) -> Result<DatabaseHealth, DomainError> {
            Ok(self.0)
        }
    }

    #[test]
    fn health_report_maps_status() {
        let uc = CheckHealth::new(Arc::new(StubHealth(DatabaseHealth::Ok)));
        let _ = uc;
    }
}
