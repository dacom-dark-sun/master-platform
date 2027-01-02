pub mod crm;
pub mod identity;
pub mod messaging;
pub mod operator;
pub mod orders;
pub mod qr;
pub mod showcase;
pub mod social;

use async_trait::async_trait;
use master_platform_domain::ports::{DatabaseHealth, HealthCheckPort};
use master_platform_domain::DomainError;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, PgPool};
use std::time::Duration;

const MIGRATION_ADVISORY_LOCK_KEY: i64 = 74_820_190_001;

pub async fn connect_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
}

/// Применяет вшитые миграции sqlx строго под advisory lock, исключая гонку при рестарте.
pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await?;

    let result = sqlx::migrate!("./migrations").run(&mut *conn).await;

    let unlock_res = sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_ADVISORY_LOCK_KEY)
        .fetch_one(&mut *conn)
        .await;

    match unlock_res {
        Ok(true) => {}
        Ok(false) => {
            tracing::warn!("migration advisory lock was not held on unlock; closing connection");
            let _ = conn.detach().close().await;
        }
        Err(unlock_err) => {
            tracing::error!(error = %unlock_err, "failed to release migration advisory lock; closing connection");
            let _ = conn.detach().close().await;
        }
    }

    result.map_err(sqlx::Error::from)
}

#[derive(Clone)]
pub struct PgHealthChecker {
    pool: PgPool,
}

impl PgHealthChecker {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl HealthCheckPort for PgHealthChecker {
    async fn check_database(&self) -> Result<DatabaseHealth, DomainError> {
        sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "database health check failed");
                DomainError::ServiceUnavailable("База данных недоступна".into())
            })?;
        Ok(DatabaseHealth::Ok)
    }
}

#[derive(Clone, Default)]
pub struct NoopHealthChecker;

#[async_trait]
impl HealthCheckPort for NoopHealthChecker {
    async fn check_database(&self) -> Result<DatabaseHealth, DomainError> {
        Ok(DatabaseHealth::NotConfigured)
    }
}
