use async_trait::async_trait;
use master_platform_domain::qr::{QrCodeRecord, QrRepo, ResolvedQrTarget};
use master_platform_domain::{DomainError, MasterId, Slug};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PgQrRepo {
    pool: PgPool,
}

impl PgQrRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_qr(row: &sqlx::postgres::PgRow) -> Result<QrCodeRecord, DomainError> {
        Ok(QrCodeRecord {
            id: row.try_get("id").map_err(map_sqlx_err)?,
            master_id: MasterId(row.try_get("master_id").map_err(map_sqlx_err)?),
            code: row.try_get("code").map_err(map_sqlx_err)?,
            label: row.try_get("label").map_err(map_sqlx_err)?,
            welcome_bonus_points: row.try_get("welcome_bonus_points").map_err(map_sqlx_err)?,
            is_pinned: row.try_get("is_pinned").map_err(map_sqlx_err)?,
            scans_count: row.try_get("scans_count").map_err(map_sqlx_err)?,
            clients_count: row.try_get("clients_count").map_err(map_sqlx_err)?,
            orders_count: row.try_get("orders_count").map_err(map_sqlx_err)?,
            created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
            updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
        })
    }
}

fn map_sqlx_err(err: sqlx::Error) -> DomainError {
    match &err {
        sqlx::Error::Database(db_err) => {
            let sql_state = db_err.code().map(|c| c.into_owned()).unwrap_or_default();
            tracing::error!(error_kind = "database", sql_state = %sql_state, "postgres qr repository error");
            if sql_state == "23505" {
                return DomainError::Conflict("QR-код с таким коротким адресом уже существует".into());
            }
        }
        sqlx::Error::RowNotFound => {
            return DomainError::NotFound("QR-код не найден".into());
        }
        _ => {
            tracing::error!(error_kind = "other", "postgres qr repository error");
        }
    }
    DomainError::Internal("Ошибка хранилища данных".into())
}

const QR_COLUMNS: &str = "id, master_id, code, label, welcome_bonus_points, is_pinned, \
    scans_count, clients_count, orders_count, created_at, updated_at";

#[async_trait]
impl QrRepo for PgQrRepo {
    async fn list_by_master(&self, master_id: MasterId) -> Result<Vec<QrCodeRecord>, DomainError> {
        let sql = format!(
            "SELECT {QR_COLUMNS} FROM qr_codes
             WHERE master_id = $1
             ORDER BY is_pinned DESC, created_at DESC
             LIMIT 200"
        );
        let rows = sqlx::query(&sql)
            .bind(master_id.0)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        rows.iter().map(Self::map_qr).collect()
    }

    async fn find_by_id_for_master(
        &self,
        master_id: MasterId,
        qr_id: Uuid,
    ) -> Result<Option<QrCodeRecord>, DomainError> {
        let sql = format!("SELECT {QR_COLUMNS} FROM qr_codes WHERE id = $1 AND master_id = $2");
        let row = sqlx::query(&sql)
            .bind(qr_id)
            .bind(master_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        row.as_ref().map(Self::map_qr).transpose()
    }

    async fn exists_by_id(&self, qr_id: Uuid) -> Result<bool, DomainError> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM qr_codes WHERE id = $1)")
                .bind(qr_id)
                .fetch_one(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        Ok(exists)
    }

    async fn find_master_slug(&self, master_id: MasterId) -> Result<Option<Slug>, DomainError> {
        let raw: Option<String> = sqlx::query_scalar("SELECT slug FROM masters WHERE id = $1")
            .bind(master_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        raw.map(|s| Slug::parse(&s)).transpose()
    }

    async fn create_qr(
        &self,
        master_id: MasterId,
        code: &str,
        label: &str,
        welcome_bonus_points: i32,
        is_pinned: bool,
    ) -> Result<QrCodeRecord, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

        if is_pinned {
            sqlx::query(
                "UPDATE qr_codes SET is_pinned = FALSE, updated_at = now()
                 WHERE master_id = $1 AND is_pinned = TRUE",
            )
            .bind(master_id.0)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        }

        let id = Uuid::now_v7();
        let sql = format!(
            "INSERT INTO qr_codes (id, master_id, code, label, welcome_bonus_points, is_pinned)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING {QR_COLUMNS}"
        );
        let row = sqlx::query(&sql)
            .bind(id)
            .bind(master_id.0)
            .bind(code)
            .bind(label)
            .bind(welcome_bonus_points)
            .bind(is_pinned)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

        tx.commit().await.map_err(map_sqlx_err)?;
        Self::map_qr(&row)
    }

    async fn pin_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<QrCodeRecord, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

        sqlx::query(
            "UPDATE qr_codes SET is_pinned = FALSE, updated_at = now()
             WHERE master_id = $1 AND is_pinned = TRUE AND id <> $2",
        )
        .bind(master_id.0)
        .bind(qr_id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_err)?;

        let sql = format!(
            "UPDATE qr_codes SET is_pinned = TRUE, updated_at = now()
             WHERE id = $1 AND master_id = $2
             RETURNING {QR_COLUMNS}"
        );
        let row = sqlx::query(&sql)
            .bind(qr_id)
            .bind(master_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

        tx.commit().await.map_err(map_sqlx_err)?;
        Self::map_qr(&row)
    }

    async fn delete_qr(&self, master_id: MasterId, qr_id: Uuid) -> Result<(), DomainError> {
        let res = sqlx::query("DELETE FROM qr_codes WHERE id = $1 AND master_id = $2")
            .bind(qr_id)
            .bind(master_id.0)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        if res.rows_affected() == 0 {
            return Err(DomainError::NotFound("QR-код не найден".into()));
        }
        Ok(())
    }

    async fn resolve_and_increment_scan(
        &self,
        code: &str,
    ) -> Result<Option<ResolvedQrTarget>, DomainError> {
        let row = sqlx::query(
            "UPDATE qr_codes q
             SET scans_count = q.scans_count + 1, updated_at = now()
             FROM masters m
             WHERE q.code = $1
               AND q.master_id = m.id
               AND m.is_published = TRUE
               AND m.is_blocked = FALSE
             RETURNING q.id, q.master_id, m.slug, q.code, q.label, q.welcome_bonus_points",
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let Some(r) = row else {
            return Ok(None);
        };
        let slug_raw: String = r.try_get("slug").map_err(map_sqlx_err)?;
        Ok(Some(ResolvedQrTarget {
            qr_id: r.try_get("id").map_err(map_sqlx_err)?,
            master_id: MasterId(r.try_get("master_id").map_err(map_sqlx_err)?),
            master_slug: Slug::parse(&slug_raw)?,
            code: r.try_get("code").map_err(map_sqlx_err)?,
            label: r.try_get("label").map_err(map_sqlx_err)?,
            welcome_bonus_points: r.try_get("welcome_bonus_points").map_err(map_sqlx_err)?,
        }))
    }
}
