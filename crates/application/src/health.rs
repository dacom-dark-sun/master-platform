use master_platform_domain::ports::{DatabaseHealth, HealthCheckPort};
use master_platform_domain::DomainError;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReport {
    pub status: &'static str,
    pub version: &'static str,
    pub database: &'static str,
}

#[derive(Clone)]
pub struct CheckHealth {
    health_port: Arc<dyn HealthCheckPort>,
    allow_no_db: bool,
}

impl CheckHealth {
    pub fn new(health_port: Arc<dyn HealthCheckPort>, allow_no_db: bool) -> Self {
        Self {
            health_port,
            allow_no_db,
        }
    }

    pub async fn execute(&self) -> Result<HealthReport, DomainError> {
        let db = match self.health_port.check_database().await? {
            DatabaseHealth::Ok => "ok",
            DatabaseHealth::NotConfigured => {
                if !self.allow_no_db {
                    return Err(DomainError::ServiceUnavailable(
                        "База данных не подключена".into(),
                    ));
                }
                "not_configured"
            }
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

    struct StubHealth(Result<DatabaseHealth, &'static str>);

    #[async_trait]
    impl HealthCheckPort for StubHealth {
        async fn check_database(&self) -> Result<DatabaseHealth, DomainError> {
            match self.0 {
                Ok(v) => Ok(v),
                Err(msg) => Err(DomainError::ServiceUnavailable(msg.into())),
            }
        }
    }

    #[tokio::test]
    async fn returns_ok_when_database_is_healthy() {
        let uc = CheckHealth::new(Arc::new(StubHealth(Ok(DatabaseHealth::Ok))), false);
        let report = uc.execute().await.unwrap();
        assert_eq!(report.status, "ok");
        assert_eq!(report.database, "ok");
    }

    #[tokio::test]
    async fn allows_not_configured_db_only_in_sandbox_mode() {
        let sandbox = CheckHealth::new(
            Arc::new(StubHealth(Ok(DatabaseHealth::NotConfigured))),
            true,
        );
        let report = sandbox.execute().await.unwrap();
        assert_eq!(report.database, "not_configured");

        let prod = CheckHealth::new(
            Arc::new(StubHealth(Ok(DatabaseHealth::NotConfigured))),
            false,
        );
        assert!(matches!(
            prod.execute().await,
            Err(DomainError::ServiceUnavailable(_))
        ));
    }

    #[tokio::test]
    async fn propagates_database_unavailability() {
        let uc = CheckHealth::new(Arc::new(StubHealth(Err("connection refused"))), false);
        assert!(matches!(
            uc.execute().await,
            Err(DomainError::ServiceUnavailable(_))
        ));
    }
}
