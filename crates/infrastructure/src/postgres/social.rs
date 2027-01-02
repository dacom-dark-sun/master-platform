use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use master_platform_domain::social::{
    ClaimedPurgeMediaJob, ClaimedSocialJob, CreateSocialPostInput, SocialAccount,
    SocialAccountSecrets, SocialMediaAsset, SocialMediaKind, SocialPlatform, SocialPost,
    SocialPostCursor, SocialPostKind, SocialPostPage, SocialPostStatus, SocialPostTarget,
    SocialRepoPort, SocialTargetStatus, UpdateSocialPostInput, MAX_SOCIAL_MEDIA_PER_POST,
};
use master_platform_domain::{DomainError, MasterId};
use serde_json::json;
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct PgSocialRepo {
    pool: PgPool,
}

impl PgSocialRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn load_media_by_ids(
        &self,
        master_id: MasterId,
        ids: &[Uuid],
    ) -> Result<Vec<SocialMediaAsset>, DomainError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            r#"
            SELECT id, master_id, s3_key, public_url, mime_type, media_kind, size_bytes,
                   width, height, duration_sec, is_uploaded, expires_at, deleted_at, created_at
            FROM social_media_assets
            WHERE master_id = $1 AND id = ANY($2)
            "#,
        )
        .bind(master_id.0)
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("load social media failed".into()))?;

        let mut map: HashMap<Uuid, SocialMediaAsset> = rows
            .iter()
            .map(|r| {
                let a = row_to_media(r);
                (a.id, a)
            })
            .collect();
        let mut ordered = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(asset) = map.remove(id) {
                ordered.push(asset);
            }
        }
        Ok(ordered)
    }

    async fn load_targets_for_posts(
        &self,
        post_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<SocialPostTarget>>, DomainError> {
        if post_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = sqlx::query(
            r#"
            SELECT t.id, t.post_id, t.social_account_id, a.display_name AS account_display_name,
                   t.platform, t.post_kind, t.caption_override, t.story_link_url, t.status,
                   t.external_container_id, t.external_post_id, t.external_url, t.error_message,
                   t.published_at
            FROM social_post_targets t
            JOIN social_accounts a ON a.id = t.social_account_id
            WHERE t.post_id = ANY($1)
            ORDER BY t.created_at ASC
            "#,
        )
        .bind(post_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("load social targets failed".into()))?;

        let mut grouped: HashMap<Uuid, Vec<SocialPostTarget>> = HashMap::new();
        for r in &rows {
            let t = row_to_target(r);
            grouped.entry(t.post_id).or_default().push(t);
        }
        Ok(grouped)
    }

    async fn hydrate_posts(&self, rows: Vec<sqlx::postgres::PgRow>) -> Result<Vec<SocialPost>, DomainError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let post_ids: Vec<Uuid> = rows.iter().map(|r| r.get::<Uuid, _>("id")).collect();
        let mut targets_map = self.load_targets_for_posts(&post_ids).await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: Uuid = r.get("id");
            let master_id = MasterId(r.get("master_id"));
            let media_json: serde_json::Value = r.get("media_ids");
            let media_ids: Vec<Uuid> = media_json
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                        .collect()
                })
                .unwrap_or_default();
            let media = self.load_media_by_ids(master_id, &media_ids).await?;
            let targets = targets_map.remove(&id).unwrap_or_default();
            out.push(SocialPost {
                id,
                master_id,
                title: r.get("title"),
                body: r.get("body"),
                status: SocialPostStatus::parse(r.get::<String, _>("status").as_str())
                    .unwrap_or(SocialPostStatus::Draft),
                scheduled_at: r.get("scheduled_at"),
                publish_to_clients: r.get("publish_to_clients"),
                client_target_qr_id: r.get("client_target_qr_id"),
                client_announcement_id: r.get("client_announcement_id"),
                media,
                targets,
                created_by_agent: r.get("created_by_agent"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                published_at: r.get("published_at"),
            });
        }
        Ok(out)
    }

    async fn enqueue_purge_for_unreferenced_media_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        master_id: Uuid,
        excluded_post_id: Uuid,
        media_json: &serde_json::Value,
    ) -> Result<(), DomainError> {
        let media_ids: Vec<Uuid> = media_json
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                    .collect()
            })
            .unwrap_or_default();

        for mid in media_ids {
            let still_in_use: bool = sqlx::query_scalar(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM social_posts
                    WHERE master_id = $1
                      AND id <> $2
                      AND status IN ('draft', 'scheduled', 'publishing', 'partial_failed', 'failed')
                      AND media_ids @> to_jsonb($3::text)
                )
                "#,
            )
            .bind(master_id)
            .bind(excluded_post_id)
            .bind(mid.to_string())
            .fetch_one(&mut **tx)
            .await
            .map_err(|_| DomainError::Internal("check social media reuse failed".into()))?;

            if !still_in_use {
                // Атомарно помечаем deleted_at в транзакции (исключаем гонку с duplicate_post)
                // и ставим durable outbox-задачу purge_social_media в очередь jobs.
                if let Some(row) = sqlx::query(
                    r#"
                    UPDATE social_media_assets
                    SET deleted_at = now()
                    WHERE id = $1 AND master_id = $2 AND deleted_at IS NULL
                    RETURNING id, s3_key, public_url
                    "#,
                )
                .bind(mid)
                .bind(master_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|_| DomainError::Internal("mark social media deleted tx failed".into()))?
                {
                    let asset_id: Uuid = row.get("id");
                    let s3_key: String = row.get("s3_key");
                    let public_url: String = row.get("public_url");
                    let job_id = Uuid::now_v7();
                    let dedup = format!("purge-social-media:{asset_id}");
                    sqlx::query(
                        r#"
                        INSERT INTO jobs (id, job_type, status, run_at, attempts, max_attempts, dedup_key, payload)
                        VALUES ($1, 'purge_social_media', 'pending', now(), 0, 5, $2, $3)
                        ON CONFLICT (dedup_key) DO NOTHING
                        "#,
                    )
                    .bind(job_id)
                    .bind(dedup)
                    .bind(json!({
                        "asset_id": asset_id,
                        "s3_key": s3_key,
                        "public_url": public_url
                    }))
                    .execute(&mut **tx)
                    .await
                    .map_err(|_| DomainError::Internal("enqueue purge_social_media failed".into()))?;
                }
            }
        }
        Ok(())
    }

    async fn recompute_post_status_and_enqueue_purge(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        post_id: Uuid,
    ) -> Result<(), DomainError> {
        let post_row = sqlx::query(
            r#"
            SELECT master_id, publish_to_clients, client_announcement_id, media_ids, status
            FROM social_posts
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(post_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| DomainError::Internal("recompute post lock failed".into()))?;

        let Some(post_row) = post_row else {
            return Ok(());
        };
        let master_id: Uuid = post_row.get("master_id");
        let publish_to_clients: bool = post_row.get("publish_to_clients");
        let client_announcement_id: Option<Uuid> = post_row.get("client_announcement_id");
        let media_json: serde_json::Value = post_row.get("media_ids");

        let target_statuses: Vec<String> = sqlx::query_scalar(
            "SELECT status FROM social_post_targets WHERE post_id = $1",
        )
        .bind(post_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(|_| DomainError::Internal("load target statuses failed".into()))?;

        let has_failed_client_job: bool = if publish_to_clients && client_announcement_id.is_none() {
            sqlx::query_scalar(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM jobs
                    WHERE job_type = 'publish_social_post'
                      AND status = 'failed'
                      AND payload->>'post_id' = $1
                      AND payload->>'target_id' IS NULL
                )
                "#,
            )
            .bind(post_id.to_string())
            .fetch_one(&mut **tx)
            .await
            .map_err(|_| DomainError::Internal("check failed client broadcast job failed".into()))?
        } else {
            false
        };

        let clients_failed = publish_to_clients && client_announcement_id.is_none() && has_failed_client_job;
        let clients_pending = publish_to_clients && client_announcement_id.is_none() && !clients_failed;
        let any_active = clients_pending
            || target_statuses.iter().any(|s| {
                matches!(s.as_str(), "scheduled" | "publishing" | "awaiting_container")
            });

        let any_published = (publish_to_clients && client_announcement_id.is_some())
            || target_statuses.iter().any(|s| s == "published");
        let any_failed = clients_failed || target_statuses.iter().any(|s| s == "failed");

        let new_status = if any_active {
            "publishing"
        } else if any_published && !any_failed {
            "published"
        } else if any_published && any_failed {
            "partial_failed"
        } else if any_failed {
            "failed"
        } else {
            "cancelled"
        };

        let is_terminal = !any_active;
        sqlx::query(
            r#"
            UPDATE social_posts
            SET status = $2,
                published_at = CASE WHEN $3 AND published_at IS NULL THEN now() ELSE published_at END,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(post_id)
        .bind(new_status)
        .bind(new_status == "published" || new_status == "partial_failed")
        .execute(&mut **tx)
        .await
        .map_err(|_| DomainError::Internal("update social_post status failed".into()))?;

        // Когда публикация полностью завершена (published) или отменена (cancelled),
        // ставим неиспользуемые медиафайлы в durable outbox purge_social_media.
        if is_terminal && (new_status == "published" || new_status == "cancelled") {
            Self::enqueue_purge_for_unreferenced_media_tx(tx, master_id, post_id, &media_json)
                .await?;
        }
        Ok(())
    }

    async fn enqueue_jobs_for_post_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        post_id: Uuid,
        master_id: MasterId,
        run_at: DateTime<Utc>,
        publish_to_clients: bool,
        target_ids: &[Uuid],
    ) -> Result<(), DomainError> {
        if publish_to_clients {
            let job_id = Uuid::now_v7();
            let dedup = format!("social-clients:{post_id}:{}", job_id.simple());
            sqlx::query(
                r#"
                INSERT INTO jobs (id, job_type, status, run_at, attempts, max_attempts, dedup_key, payload)
                VALUES ($1, 'publish_social_post', 'pending', $2, 0, 5, $3, $4)
                "#,
            )
            .bind(job_id)
            .bind(run_at)
            .bind(dedup)
            .bind(json!({
                "post_id": post_id,
                "master_id": master_id.0,
                "target_id": serde_json::Value::Null
            }))
            .execute(&mut **tx)
            .await
            .map_err(|_| DomainError::Internal("enqueue client broadcast job failed".into()))?;
        }

        for tid in target_ids {
            let job_id = Uuid::now_v7();
            let dedup = format!("social-target:{tid}:{}", job_id.simple());
            sqlx::query(
                r#"
                INSERT INTO jobs (id, job_type, status, run_at, attempts, max_attempts, dedup_key, payload)
                VALUES ($1, 'publish_social_post', 'pending', $2, 0, 5, $3, $4)
                "#,
            )
            .bind(job_id)
            .bind(run_at)
            .bind(dedup)
            .bind(json!({
                "post_id": post_id,
                "master_id": master_id.0,
                "target_id": tid
            }))
            .execute(&mut **tx)
            .await
            .map_err(|_| DomainError::Internal("enqueue social target job failed".into()))?;
        }
        Ok(())
    }
}

#[async_trait]
impl SocialRepoPort for PgSocialRepo {
    async fn list_accounts(&self, master_id: MasterId) -> Result<Vec<SocialAccount>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, master_id, platform, display_name, external_id,
                   (secondary_token_enc IS NOT NULL AND secondary_token_enc <> '') AS has_secondary_token,
                   token_expires_at, is_active, created_at, updated_at
            FROM social_accounts
            WHERE master_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(master_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("list social accounts failed".into()))?;

        Ok(rows.iter().map(row_to_account).collect())
    }

    async fn upsert_account(
        &self,
        master_id: MasterId,
        platform: SocialPlatform,
        display_name: &str,
        external_id: &str,
        access_token_enc: &str,
        refresh_token_enc: Option<&str>,
        secondary_token_enc: Option<&str>,
        token_expires_at: Option<DateTime<Utc>>,
    ) -> Result<SocialAccount, DomainError> {
        let id = Uuid::now_v7();
        let row = sqlx::query(
            r#"
            INSERT INTO social_accounts (
                id, master_id, platform, display_name, external_id,
                access_token_enc, refresh_token_enc, secondary_token_enc, token_expires_at, is_active
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, TRUE)
            ON CONFLICT (master_id, platform, external_id) DO UPDATE
            SET display_name = EXCLUDED.display_name,
                access_token_enc = CASE WHEN EXCLUDED.access_token_enc <> '' THEN EXCLUDED.access_token_enc ELSE social_accounts.access_token_enc END,
                refresh_token_enc = COALESCE(EXCLUDED.refresh_token_enc, social_accounts.refresh_token_enc),
                secondary_token_enc = COALESCE(EXCLUDED.secondary_token_enc, social_accounts.secondary_token_enc),
                token_expires_at = COALESCE(EXCLUDED.token_expires_at, social_accounts.token_expires_at),
                is_active = TRUE,
                updated_at = now()
            RETURNING id, master_id, platform, display_name, external_id,
                      (secondary_token_enc IS NOT NULL AND secondary_token_enc <> '') AS has_secondary_token,
                      token_expires_at, is_active, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(master_id.0)
        .bind(platform.as_str())
        .bind(display_name)
        .bind(external_id)
        .bind(access_token_enc)
        .bind(refresh_token_enc)
        .bind(secondary_token_enc)
        .bind(token_expires_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("upsert social account failed".into()))?;

        Ok(row_to_account(&row))
    }

    async fn delete_account(
        &self,
        master_id: MasterId,
        account_id: Uuid,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("delete social account tx failed".into()))?;

        // Закрываем ожидающие задачи для целей этого аккаунта, чтобы не оставлять «сиротские» jobs.
        let target_ids: Vec<String> = sqlx::query_scalar(
            "SELECT id::text FROM social_post_targets WHERE social_account_id = $1 AND master_id = $2",
        )
        .bind(account_id)
        .bind(master_id.0)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("list account targets failed".into()))?;

        if !target_ids.is_empty() {
            sqlx::query(
                r#"
                UPDATE jobs
                SET status = 'done', last_error_code = 'ACCOUNT_DELETED', updated_at = now()
                WHERE job_type IN ('publish_social_post', 'poll_ig_container')
                  AND status = 'pending'
                  AND payload->>'target_id' = ANY($1)
                "#,
            )
            .bind(&target_ids)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("cancel deleted account jobs failed".into()))?;
        }

        let affected_post_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT post_id FROM social_post_targets WHERE social_account_id = $1 AND master_id = $2",
        )
        .bind(account_id)
        .bind(master_id.0)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("list affected social posts failed".into()))?;

        let res = sqlx::query(
            "DELETE FROM social_accounts WHERE id = $1 AND master_id = $2",
        )
        .bind(account_id)
        .bind(master_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("delete social account failed".into()))?;

        // Пересчитываем статус затронутых запланированных/публикующихся постов после каскадного удаления целей.
        for pid in affected_post_ids {
            let st: Option<String> = sqlx::query_scalar(
                "SELECT status FROM social_posts WHERE id = $1 AND master_id = $2",
            )
            .bind(pid)
            .bind(master_id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("check affected post status failed".into()))?;
            if matches!(st.as_deref(), Some("scheduled" | "publishing")) {
                Self::recompute_post_status_and_enqueue_purge(&mut tx, pid).await?;
            }
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("delete social account commit failed".into()))?;
        Ok(res.rows_affected() > 0)
    }

    async fn load_account_secrets(
        &self,
        master_id: MasterId,
        account_id: Uuid,
    ) -> Result<Option<SocialAccountSecrets>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, master_id, platform, display_name, external_id,
                   access_token_enc, refresh_token_enc, secondary_token_enc,
                   (secondary_token_enc IS NOT NULL AND secondary_token_enc <> '') AS has_secondary_token,
                   token_expires_at, is_active, created_at, updated_at
            FROM social_accounts
            WHERE id = $1 AND master_id = $2 AND is_active = TRUE
            "#,
        )
        .bind(account_id)
        .bind(master_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("load social account secrets failed".into()))?;

        Ok(row.map(|r| SocialAccountSecrets {
            account: row_to_account(&r),
            access_token_enc: r.get("access_token_enc"),
            refresh_token_enc: r.get("refresh_token_enc"),
            secondary_token_enc: r.get("secondary_token_enc"),
        }))
    }

    async fn list_expiring_accounts(
        &self,
        before: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<SocialAccountSecrets>, DomainError> {
        // Атомарный захват с FOR UPDATE SKIP LOCKED и backoff >= 10 минут на повторную попытку,
        // исключая постоянный опрос внешних API каждые 2 секунды и аккаунты без refresh-токена.
        let rows = sqlx::query(
            r#"
            WITH picked AS (
                SELECT id
                FROM social_accounts
                WHERE is_active = TRUE
                  AND token_expires_at IS NOT NULL
                  AND token_expires_at <= $1
                  AND updated_at <= now() - interval '10 minutes'
                  AND (
                      platform = 'instagram'
                      OR (platform = 'vk_group' AND refresh_token_enc IS NOT NULL AND refresh_token_enc <> '')
                  )
                ORDER BY token_expires_at ASC
                LIMIT $2
                FOR UPDATE SKIP LOCKED
            )
            UPDATE social_accounts sa
            SET updated_at = now()
            FROM picked
            WHERE sa.id = picked.id
            RETURNING sa.id, sa.master_id, sa.platform, sa.display_name, sa.external_id,
                      sa.access_token_enc, sa.refresh_token_enc, sa.secondary_token_enc,
                      (sa.secondary_token_enc IS NOT NULL AND sa.secondary_token_enc <> '') AS has_secondary_token,
                      sa.token_expires_at, sa.is_active, sa.created_at, sa.updated_at
            "#,
        )
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("list expiring accounts failed".into()))?;

        Ok(rows
            .iter()
            .map(|r| SocialAccountSecrets {
                account: row_to_account(r),
                access_token_enc: r.get("access_token_enc"),
                refresh_token_enc: r.get("refresh_token_enc"),
                secondary_token_enc: r.get("secondary_token_enc"),
            })
            .collect())
    }

    async fn update_account_tokens(
        &self,
        account_id: Uuid,
        access_token_enc: Option<&str>,
        refresh_token_enc: Option<&str>,
        secondary_token_enc: Option<&str>,
        token_expires_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE social_accounts
            SET access_token_enc = COALESCE($2, access_token_enc),
                refresh_token_enc = COALESCE($3, refresh_token_enc),
                secondary_token_enc = COALESCE($4, secondary_token_enc),
                token_expires_at = $5,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(account_id)
        .bind(access_token_enc)
        .bind(refresh_token_enc)
        .bind(secondary_token_enc)
        .bind(token_expires_at)
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("update social account tokens failed".into()))?;
        Ok(())
    }

    async fn create_media_asset(
        &self,
        asset: &SocialMediaAsset,
    ) -> Result<SocialMediaAsset, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO social_media_assets (
                id, master_id, s3_key, public_url, mime_type, media_kind,
                size_bytes, width, height, duration_sec, is_uploaded, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, FALSE, $11)
            RETURNING id, master_id, s3_key, public_url, mime_type, media_kind, size_bytes,
                      width, height, duration_sec, is_uploaded, expires_at, deleted_at, created_at
            "#,
        )
        .bind(asset.id)
        .bind(asset.master_id.0)
        .bind(&asset.s3_key)
        .bind(&asset.public_url)
        .bind(&asset.mime_type)
        .bind(asset.media_kind.as_str())
        .bind(asset.size_bytes)
        .bind(asset.width)
        .bind(asset.height)
        .bind(asset.duration_sec)
        .bind(asset.expires_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("create social media asset failed".into()))?;

        Ok(row_to_media(&row))
    }

    async fn confirm_media_asset(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
        public_url_override: Option<&str>,
        size_bytes_override: Option<i64>,
        width: Option<i32>,
        height: Option<i32>,
        duration_sec: Option<i32>,
    ) -> Result<SocialMediaAsset, DomainError> {
        let row = sqlx::query(
            r#"
            UPDATE social_media_assets
            SET is_uploaded = TRUE,
                public_url = COALESCE($3, public_url),
                size_bytes = COALESCE($4, size_bytes),
                width = COALESCE($5, width),
                height = COALESCE($6, height),
                duration_sec = COALESCE($7, duration_sec)
            WHERE id = $1 AND master_id = $2 AND deleted_at IS NULL
            RETURNING id, master_id, s3_key, public_url, mime_type, media_kind, size_bytes,
                      width, height, duration_sec, is_uploaded, expires_at, deleted_at, created_at
            "#,
        )
        .bind(asset_id)
        .bind(master_id.0)
        .bind(public_url_override)
        .bind(size_bytes_override)
        .bind(width)
        .bind(height)
        .bind(duration_sec)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("confirm social media failed".into()))?
        .ok_or_else(|| {
            DomainError::Forbidden("Медиафайл не найден или принадлежит другой мастерской".into())
        })?;

        Ok(row_to_media(&row))
    }

    async fn get_media_asset_for_master(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
    ) -> Result<Option<SocialMediaAsset>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, master_id, s3_key, public_url, mime_type, media_kind, size_bytes,
                   width, height, duration_sec, is_uploaded, expires_at, deleted_at, created_at
            FROM social_media_assets
            WHERE id = $1 AND master_id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(asset_id)
        .bind(master_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("get social media asset failed".into()))?;
        Ok(row.as_ref().map(row_to_media))
    }

    async fn enqueue_expired_social_media_purges(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<usize, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("enqueue expired media tx failed".into()))?;

        let rows = sqlx::query(
            r#"
            WITH expired AS (
                SELECT sma.id
                FROM social_media_assets sma
                WHERE sma.deleted_at IS NULL
                  AND (
                      sma.expires_at <= $1
                      OR (sma.is_uploaded = FALSE AND sma.created_at <= $1 - interval '2 hours')
                  )
                  AND NOT EXISTS (
                      SELECT 1 FROM social_posts sp
                      WHERE sp.master_id = sma.master_id
                        AND sp.status IN ('scheduled', 'publishing')
                        AND sp.media_ids @> to_jsonb(sma.id::text)
                  )
                ORDER BY sma.expires_at ASC
                LIMIT $2
                FOR UPDATE SKIP LOCKED
            )
            UPDATE social_media_assets sma
            SET deleted_at = now()
            FROM expired
            WHERE sma.id = expired.id
            RETURNING sma.id, sma.s3_key, sma.public_url
            "#,
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("select expired social media failed".into()))?;

        let count = rows.len();
        for r in rows {
            let asset_id: Uuid = r.get("id");
            let s3_key: String = r.get("s3_key");
            let public_url: String = r.get("public_url");
            let job_id = Uuid::now_v7();
            let dedup = format!("purge-social-media:{asset_id}");
            sqlx::query(
                r#"
                INSERT INTO jobs (id, job_type, status, run_at, attempts, max_attempts, dedup_key, payload)
                VALUES ($1, 'purge_social_media', 'pending', now(), 0, 5, $2, $3)
                ON CONFLICT (dedup_key) DO NOTHING
                "#,
            )
            .bind(job_id)
            .bind(dedup)
            .bind(json!({
                "asset_id": asset_id,
                "s3_key": s3_key,
                "public_url": public_url
            }))
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("insert expired purge job failed".into()))?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("enqueue expired media commit failed".into()))?;
        Ok(count)
    }

    async fn claim_purge_media_jobs(
        &self,
        limit: i64,
    ) -> Result<Vec<ClaimedPurgeMediaJob>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("claim purge media tx failed".into()))?;

        sqlx::query(
            r#"
            UPDATE jobs
            SET status = 'pending', updated_at = now()
            WHERE job_type = 'purge_social_media'
              AND status = 'processing'
              AND updated_at < now() - interval '5 minutes'
            "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("reclaim stale purge jobs failed".into()))?;

        let rows = sqlx::query(
            r#"
            WITH picked AS (
                SELECT id
                FROM jobs
                WHERE job_type = 'purge_social_media'
                  AND status = 'pending'
                  AND run_at <= now()
                ORDER BY run_at ASC, created_at ASC
                LIMIT $1
                FOR UPDATE SKIP LOCKED
            )
            UPDATE jobs j
            SET status = 'processing',
                attempts = j.attempts + 1,
                updated_at = now()
            FROM picked
            WHERE j.id = picked.id
            RETURNING j.id, j.attempts, j.max_attempts, j.payload
            "#,
        )
        .bind(limit)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("claim purge media query failed".into()))?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let payload: serde_json::Value = r.get("payload");
            let Some(asset_id) = payload
                .get("asset_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            let s3_key = payload
                .get("s3_key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let public_url = payload
                .get("public_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            out.push(ClaimedPurgeMediaJob {
                job_id: r.get("id"),
                asset_id,
                s3_key,
                public_url,
                attempts: r.get("attempts"),
                max_attempts: r.get("max_attempts"),
            });
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("claim purge media commit failed".into()))?;
        Ok(out)
    }

    async fn mark_purge_media_done(&self, job_id: Uuid, asset_id: Uuid) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("purge done tx failed".into()))?;
        sqlx::query("UPDATE social_media_assets SET deleted_at = COALESCE(deleted_at, now()) WHERE id = $1")
            .bind(asset_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark purge asset deleted failed".into()))?;
        sqlx::query("UPDATE jobs SET status = 'done', last_error_code = NULL, updated_at = now() WHERE id = $1")
            .bind(job_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark purge job done failed".into()))?;
        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("purge done commit failed".into()))?;
        Ok(())
    }

    async fn mark_purge_media_failed(
        &self,
        job_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        err: &str,
    ) -> Result<(), DomainError> {
        let safe_err: String = err.chars().take(120).collect();
        if attempts < max_attempts {
            let backoff_secs = 30i64 * (1i64 << (attempts.clamp(1, 5) - 1));
            sqlx::query(
                "UPDATE jobs SET status = 'pending', run_at = now() + ($2 || ' seconds')::interval, last_error_code = $3, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(backoff_secs.to_string())
            .bind(safe_err)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("retry purge job failed".into()))?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = 'failed', last_error_code = $2, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(safe_err)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("fail purge job failed".into()))?;
        }
        Ok(())
    }

    async fn create_post(
        &self,
        master_id: MasterId,
        input: &CreateSocialPostInput,
        title: &str,
        body: &str,
        idempotency_key: Option<&str>,
    ) -> Result<SocialPost, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("social post tx begin failed".into()))?;

        // Идемпотентность по (master_id, idempotency_key)
        if let Some(key) = idempotency_key {
            if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM social_posts WHERE master_id = $1 AND idempotency_key = $2",
            )
            .bind(master_id.0)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("social post idemp lookup failed".into()))?
            {
                tx.commit().await.ok();
                return self
                    .get_post_for_master(master_id, existing_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()));
            }
        }

        // Проверяем принадлежность всех медиафайлов этому мастеру под FOR SHARE,
        // исключая параллельное удаление ассета фоновой очисткой или отменой.
        for mid in &input.media_ids {
            let owned: Option<bool> = sqlx::query_scalar(
                "SELECT is_uploaded FROM social_media_assets WHERE id = $1 AND master_id = $2 AND deleted_at IS NULL FOR SHARE",
            )
            .bind(mid)
            .bind(master_id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("verify media owner failed".into()))?;
            match owned {
                Some(true) => {}
                Some(false) => {
                    return Err(DomainError::Validation(
                        "Один из медиафайлов ещё не завершил загрузку".into(),
                    ));
                }
                None => {
                    return Err(DomainError::Forbidden(
                        "Медиафайл недоступен для вашей мастерской".into(),
                    ));
                }
            }
        }

        // Проверяем QR-сегмент, если задан
        if let Some(qr_id) = input.client_target_qr_id {
            let qr_exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM qr_codes WHERE id = $1 AND master_id = $2)",
            )
            .bind(qr_id)
            .bind(master_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("verify qr owner failed".into()))?;
            if !qr_exists {
                return Err(DomainError::Forbidden(
                    "Указанный QR-код недоступен для вашей мастерской".into(),
                ));
            }
        }

        // Проверяем принадлежность и совместимость всех выбранных соцсетей
        let mut resolved_targets: Vec<(Uuid, SocialPlatform, SocialPostKind, Option<String>, Option<String>)> =
            Vec::with_capacity(input.targets.len());
        let has_media = !input.media_ids.is_empty();
        for t in &input.targets {
            let platform_raw: Option<String> = sqlx::query_scalar(
                "SELECT platform FROM social_accounts WHERE id = $1 AND master_id = $2 AND is_active = TRUE",
            )
            .bind(t.social_account_id)
            .bind(master_id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("verify social account owner failed".into()))?;

            let Some(p_str) = platform_raw else {
                return Err(DomainError::Forbidden(
                    "Выбранный канал соцсети недоступен для вашей мастерской".into(),
                ));
            };
            let platform = SocialPlatform::parse(&p_str)?;
            if !platform.supports_kind(t.post_kind) {
                return Err(DomainError::Validation(format!(
                    "Формат {} не поддерживается для площадки {}",
                    t.post_kind.as_str(),
                    platform.as_str()
                )));
            }
            let effective_text = t
                .caption_override
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(body);
            let max_chars = platform.max_caption_chars(has_media);
            if effective_text.chars().count() > max_chars {
                return Err(DomainError::Validation(format!(
                    "Текст для {} превышает лимит {} символов",
                    platform.as_str(),
                    max_chars
                )));
            }
            if matches!(t.post_kind, SocialPostKind::Story | SocialPostKind::Reel) && !has_media {
                return Err(DomainError::Validation(
                    "Для Истории и Reels требуется фото, видео или карточка-подложка".into(),
                ));
            }
            resolved_targets.push((
                t.social_account_id,
                platform,
                t.post_kind,
                t.caption_override.clone(),
                t.story_link_url.clone(),
            ));
        }

        let post_id = Uuid::now_v7();
        let initial_status = if input.save_as_draft {
            "draft"
        } else {
            "scheduled"
        };
        let target_status = if input.save_as_draft {
            "draft"
        } else {
            "scheduled"
        };
        let media_ids_json = serde_json::to_value(
            input
                .media_ids
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>(),
        )
        .unwrap_or_else(|_| json!([]));

        let insert_res = sqlx::query(
            r#"
            INSERT INTO social_posts (
                id, master_id, title, body, status, scheduled_at,
                publish_to_clients, client_target_qr_id, media_ids,
                created_by_agent, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(post_id)
        .bind(master_id.0)
        .bind(title)
        .bind(body)
        .bind(initial_status)
        .bind(input.scheduled_at)
        .bind(input.publish_to_clients)
        .bind(input.client_target_qr_id)
        .bind(media_ids_json)
        .bind(input.created_by_agent)
        .bind(idempotency_key)
        .execute(&mut *tx)
        .await;

        if let Err(err) = insert_res {
            // Защита от гонки параллельных запросов с одинаковым Idempotency-Key (23505 unique_violation).
            if let Some(key) = idempotency_key {
                let is_unique = err
                    .as_database_error()
                    .and_then(|e| e.code())
                    .map(|c| c == "23505")
                    .unwrap_or(false);
                if is_unique {
                    let _ = tx.rollback().await;
                    if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
                        "SELECT id FROM social_posts WHERE master_id = $1 AND idempotency_key = $2",
                    )
                    .bind(master_id.0)
                    .bind(key)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(|_| DomainError::Internal("social post idemp retry lookup failed".into()))?
                    {
                        return self
                            .get_post_for_master(master_id, existing_id)
                            .await?
                            .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()));
                    }
                }
            }
            return Err(DomainError::Internal("insert social_post failed".into()));
        }

        let mut target_ids = Vec::with_capacity(resolved_targets.len());
        for (acc_id, platform, kind, cap_ov, story_link) in resolved_targets {
            let tid = Uuid::now_v7();
            let inserted: Option<Uuid> = sqlx::query_scalar(
                r#"
                INSERT INTO social_post_targets (
                    id, post_id, master_id, social_account_id, platform, post_kind,
                    caption_override, story_link_url, status
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                ON CONFLICT (post_id, social_account_id, post_kind) DO NOTHING
                RETURNING id
                "#,
            )
            .bind(tid)
            .bind(post_id)
            .bind(master_id.0)
            .bind(acc_id)
            .bind(platform.as_str())
            .bind(kind.as_str())
            .bind(cap_ov)
            .bind(story_link)
            .bind(target_status)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("insert social_post_target failed".into()))?;
            if let Some(inserted_id) = inserted {
                target_ids.push(inserted_id);
            }
        }

        if !input.save_as_draft {
            let run_at = input.scheduled_at.unwrap_or_else(Utc::now);
            Self::enqueue_jobs_for_post_tx(
                &mut tx,
                post_id,
                master_id,
                run_at,
                input.publish_to_clients,
                &target_ids,
            )
            .await?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("social post commit failed".into()))?;

        self.get_post_for_master(master_id, post_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()))
    }

    async fn get_post_for_master(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<Option<SocialPost>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, master_id, title, body, status, scheduled_at,
                   publish_to_clients, client_target_qr_id, client_announcement_id,
                   media_ids, created_by_agent, created_at, updated_at, published_at
            FROM social_posts
            WHERE id = $1 AND master_id = $2
            "#,
        )
        .bind(post_id)
        .bind(master_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("get social post failed".into()))?;

        Ok(self.hydrate_posts(rows).await?.into_iter().next())
    }

    async fn list_posts(
        &self,
        master_id: MasterId,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        cursor: Option<SocialPostCursor>,
        limit: i64,
    ) -> Result<SocialPostPage, DomainError> {
        let fetch_limit = limit + 1;
        let rows = sqlx::query(
            r#"
            SELECT id, master_id, title, body, status, scheduled_at,
                   publish_to_clients, client_target_qr_id, client_announcement_id,
                   media_ids, created_by_agent, created_at, updated_at, published_at
            FROM social_posts
            WHERE master_id = $1
              AND ($2::timestamptz IS NULL OR COALESCE(scheduled_at, created_at) >= $2)
              AND ($3::timestamptz IS NULL OR COALESCE(scheduled_at, created_at) <= $3)
              AND (
                  $4::timestamptz IS NULL
                  OR (COALESCE(scheduled_at, created_at), id) < ($4, $5)
              )
            ORDER BY COALESCE(scheduled_at, created_at) DESC, id DESC
            LIMIT $6
            "#,
        )
        .bind(master_id.0)
        .bind(from)
        .bind(to)
        .bind(cursor.map(|c| c.sort_at))
        .bind(cursor.map(|c| c.id))
        .bind(fetch_limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("list social posts failed".into()))?;

        let mut items = self.hydrate_posts(rows).await?;
        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|p| SocialPostCursor {
                sort_at: p.scheduled_at.unwrap_or(p.created_at),
                id: p.id,
            })
        } else {
            None
        };
        Ok(SocialPostPage { items, next_cursor })
    }

    async fn update_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
        input: &UpdateSocialPostInput,
    ) -> Result<SocialPost, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("update social post tx begin failed".into()))?;

        let row = sqlx::query(
            r#"
            SELECT status, title, body, scheduled_at, publish_to_clients, media_ids
            FROM social_posts
            WHERE id = $1 AND master_id = $2
            FOR UPDATE
            "#,
        )
        .bind(post_id)
        .bind(master_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("lock social post failed".into()))?
        .ok_or_else(|| {
            DomainError::Forbidden("Публикация не найдена или принадлежит другой мастерской".into())
        })?;

        let cur_status: String = row.get("status");
        if !matches!(cur_status.as_str(), "draft" | "scheduled") {
            return Err(DomainError::Conflict(
                "Редактировать и переносить можно только черновики и запланированные публикации"
                    .into(),
            ));
        }
        if input.is_draft_only_agent && cur_status != "draft" {
            return Err(DomainError::Forbidden(
                "Токен с правом social:draft может редактировать только черновики".into(),
            ));
        }
        if input.is_draft_only_agent && input.approve_and_schedule {
            return Err(DomainError::Forbidden(
                "Токен с правом social:draft не может утверждать и планировать публикации".into(),
            ));
        }

        let new_title = input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| row.get("title"));
        let new_body = input
            .body
            .as_deref()
            .map(str::trim)
            .map(str::to_string)
            .unwrap_or_else(|| row.get("body"));
        let new_sched: Option<DateTime<Utc>> = match input.scheduled_at {
            Some(v) => v,
            None => row.get("scheduled_at"),
        };
        let publish_to_clients: bool = row.get("publish_to_clients");

        if input.is_agent
            && publish_to_clients
            && (cur_status != "draft" || input.approve_and_schedule)
        {
            return Err(DomainError::Forbidden(
                "Запланированную рассылку клиентам платформы может изменять и утверждать только сам мастер в сессии".into(),
            ));
        }

        if publish_to_clients {
            if new_title.chars().count() < 3 || new_title.chars().count() > 120 {
                return Err(DomainError::Validation(
                    "Для рассылки клиентам заголовок должен содержать от 3 до 120 символов".into(),
                ));
            }
            if new_title.chars().any(char::is_control) {
                return Err(DomainError::Validation(
                    "Заголовок не должен содержать управляющие символы".into(),
                ));
            }
            if new_body.chars().count() < 5 || new_body.chars().count() > 2000 {
                return Err(DomainError::Validation(
                    "Для рассылки клиентам текст должен содержать от 5 до 2000 символов".into(),
                ));
            }
        } else {
            if new_title.chars().count() < 2 || new_title.chars().count() > 140 {
                return Err(DomainError::Validation(
                    "Заголовок публикации должен содержать от 2 до 140 символов".into(),
                ));
            }
            if new_body.chars().count() > 4096 {
                return Err(DomainError::Validation(
                    "Текст публикации не должен превышать 4096 символов".into(),
                ));
            }
        }

        let existing_media_json: serde_json::Value = row.get("media_ids");
        let mut removed_media_json: Option<serde_json::Value> = None;
        let new_media_json = if let Some(ref mids) = input.media_ids {
            if mids.len() > MAX_SOCIAL_MEDIA_PER_POST {
                return Err(DomainError::Validation(format!(
                    "К одной публикации можно прикрепить не более {MAX_SOCIAL_MEDIA_PER_POST} медиафайлов"
                )));
            }
            for mid in mids {
                let ok: Option<bool> = sqlx::query_scalar(
                    "SELECT is_uploaded FROM social_media_assets WHERE id = $1 AND master_id = $2 AND deleted_at IS NULL FOR SHARE",
                )
                .bind(mid)
                .bind(master_id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("verify media owner failed".into()))?;
                if ok != Some(true) {
                    return Err(DomainError::Forbidden(
                        "Медиафайл недоступен или ещё не загружен".into(),
                    ));
                }
            }
            let removed: Vec<String> = existing_media_json
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .filter(|s| {
                            Uuid::parse_str(s)
                                .map(|u| !mids.contains(&u))
                                .unwrap_or(false)
                        })
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if !removed.is_empty() {
                removed_media_json = Some(serde_json::to_value(removed).unwrap_or_else(|_| json!([])));
            }
            serde_json::to_value(mids.iter().map(|i| i.to_string()).collect::<Vec<_>>())
                .unwrap_or_else(|_| json!([]))
        } else {
            existing_media_json
        };

        let has_media = new_media_json
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if new_body.is_empty() && !has_media {
            return Err(DomainError::Validation(
                "Добавьте текст публикации или хотя бы один медиафайл".into(),
            ));
        }

        // Проверяем лимиты текста и наличие медиа для всех привязанных соцсетей.
        let target_rows = sqlx::query(
            "SELECT platform, post_kind, caption_override FROM social_post_targets WHERE post_id = $1",
        )
        .bind(post_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("load targets for update validation failed".into()))?;
        for tr in target_rows {
            let platform = SocialPlatform::parse(tr.get::<String, _>("platform").as_str())?;
            let kind = SocialPostKind::parse(tr.get::<String, _>("post_kind").as_str())?;
            let cap_ov: Option<String> = tr.get("caption_override");
            let effective_text = cap_ov
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(new_body.as_str());
            let max_chars = platform.max_caption_chars(has_media);
            if effective_text.chars().count() > max_chars {
                return Err(DomainError::Validation(format!(
                    "Текст для {} превышает лимит {} символов",
                    platform.as_str(),
                    max_chars
                )));
            }
            if matches!(kind, SocialPostKind::Story | SocialPostKind::Reel) && !has_media {
                return Err(DomainError::Validation(
                    "Для Истории и Reels требуется фото, видео или карточка-подложка".into(),
                ));
            }
        }

        let next_status = if cur_status == "draft" && input.approve_and_schedule {
            "scheduled"
        } else {
            cur_status.as_str()
        };

        sqlx::query(
            r#"
            UPDATE social_posts
            SET title = $3,
                body = $4,
                scheduled_at = $5,
                media_ids = $6,
                status = $7,
                updated_at = now()
            WHERE id = $1 AND master_id = $2
            "#,
        )
        .bind(post_id)
        .bind(master_id.0)
        .bind(&new_title)
        .bind(&new_body)
        .bind(new_sched)
        .bind(new_media_json)
        .bind(next_status)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update social_posts row failed".into()))?;

        // Если переводим черновик в scheduled — ставим задачи в очередь.
        // Если переносим уже запланированный пост — обновляем run_at у ожидающих jobs.
        if cur_status == "draft" && next_status == "scheduled" {
            let target_ids: Vec<Uuid> = sqlx::query_scalar(
                "UPDATE social_post_targets SET status = 'scheduled', updated_at = now() WHERE post_id = $1 RETURNING id",
            )
            .bind(post_id)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("activate targets failed".into()))?;
            if !publish_to_clients && target_ids.is_empty() {
                return Err(DomainError::Validation(
                    "У черновика не выбран ни один канал публикации".into(),
                ));
            }
            let run_at = new_sched.unwrap_or_else(Utc::now);
            Self::enqueue_jobs_for_post_tx(
                &mut tx,
                post_id,
                master_id,
                run_at,
                publish_to_clients,
                &target_ids,
            )
            .await?;
        } else if cur_status == "scheduled" && input.scheduled_at.is_some() {
            let run_at = new_sched.unwrap_or_else(Utc::now);
            sqlx::query(
                r#"
                UPDATE jobs
                SET run_at = $2, updated_at = now()
                WHERE job_type = 'publish_social_post'
                  AND status = 'pending'
                  AND payload->>'post_id' = $1
                "#,
            )
            .bind(post_id.to_string())
            .bind(run_at)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("reschedule social jobs failed".into()))?;
        }

        if let Some(ref removed) = removed_media_json {
            Self::enqueue_purge_for_unreferenced_media_tx(&mut tx, master_id.0, post_id, removed)
                .await?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("update social post commit failed".into()))?;

        self.get_post_for_master(master_id, post_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()))
    }

    async fn cancel_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("cancel social post tx failed".into()))?;

        let post_row = sqlx::query(
            "SELECT status, media_ids FROM social_posts WHERE id = $1 AND master_id = $2 FOR UPDATE",
        )
        .bind(post_id)
        .bind(master_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("lock cancel social post failed".into()))?;

        let Some(post_row) = post_row else {
            return Err(DomainError::Forbidden(
                "Публикация не найдена или принадлежит другой мастерской".into(),
            ));
        };
        let cur_status: String = post_row.get("status");
        let media_json: serde_json::Value = post_row.get("media_ids");
        if matches!(cur_status.as_str(), "published" | "publishing") {
            return Err(DomainError::Conflict(
                "Публикацию, которая уже выполняется или завершена, нельзя отменить".into(),
            ));
        }

        sqlx::query(
            "UPDATE social_posts SET status = 'cancelled', updated_at = now() WHERE id = $1",
        )
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("cancel social_posts failed".into()))?;

        sqlx::query(
            "UPDATE social_post_targets SET status = 'cancelled', updated_at = now() WHERE post_id = $1 AND status IN ('draft', 'scheduled', 'failed', 'awaiting_container')",
        )
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("cancel targets failed".into()))?;

        sqlx::query(
            r#"
            UPDATE jobs
            SET status = 'done', last_error_code = 'CANCELLED', updated_at = now()
            WHERE job_type IN ('publish_social_post', 'poll_ig_container')
              AND status = 'pending'
              AND payload->>'post_id' = $1
            "#,
        )
        .bind(post_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("cancel social jobs failed".into()))?;

        Self::enqueue_purge_for_unreferenced_media_tx(&mut tx, master_id.0, post_id, &media_json)
            .await?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("cancel social post commit failed".into()))?;

        self.get_post_for_master(master_id, post_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()))
    }

    async fn retry_failed_targets(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("retry social tx failed".into()))?;

        let post_row = sqlx::query(
            "SELECT publish_to_clients, client_announcement_id FROM social_posts WHERE id = $1 AND master_id = $2 FOR UPDATE",
        )
        .bind(post_id)
        .bind(master_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("check retry post owner failed".into()))?;
        let Some(post_row) = post_row else {
            return Err(DomainError::Forbidden(
                "Публикация не найдена или принадлежит другой мастерской".into(),
            ));
        };
        let publish_to_clients: bool = post_row.get("publish_to_clients");
        let client_announcement_id: Option<Uuid> = post_row.get("client_announcement_id");

        let failed_targets: Vec<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE social_post_targets
            SET status = 'scheduled', error_message = NULL, updated_at = now()
            WHERE post_id = $1 AND master_id = $2 AND status = 'failed'
            RETURNING id
            "#,
        )
        .bind(post_id)
        .bind(master_id.0)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("reset failed targets failed".into()))?;

        let mut retry_clients = false;
        if publish_to_clients && client_announcement_id.is_none() {
            let cleared = sqlx::query(
                r#"
                UPDATE jobs
                SET status = 'done', last_error_code = 'RETRIED', updated_at = now()
                WHERE job_type = 'publish_social_post'
                  AND status = 'failed'
                  AND payload->>'post_id' = $1
                  AND payload->>'target_id' IS NULL
                "#,
            )
            .bind(post_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("reset failed client broadcast job failed".into()))?;
            retry_clients = cleared.rows_affected() > 0;
        }

        if failed_targets.is_empty() && !retry_clients {
            return Err(DomainError::Validation(
                "Нет каналов с ошибкой для повторной отправки".into(),
            ));
        }

        sqlx::query(
            "UPDATE social_posts SET status = 'scheduled', updated_at = now() WHERE id = $1",
        )
        .bind(post_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update retry post status failed".into()))?;

        Self::enqueue_jobs_for_post_tx(
            &mut tx,
            post_id,
            master_id,
            Utc::now(),
            retry_clients,
            &failed_targets,
        )
        .await?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("retry social commit failed".into()))?;

        self.get_post_for_master(master_id, post_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Публикация не найдена".into()))
    }

    async fn claim_social_jobs(&self, limit: i64) -> Result<Vec<ClaimedSocialJob>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("claim social jobs tx failed".into()))?;

        // Возвращаем зависшие задачи (> 5 минут в processing)
        sqlx::query(
            r#"
            UPDATE jobs
            SET status = 'pending', updated_at = now()
            WHERE job_type IN ('publish_social_post', 'poll_ig_container')
              AND status = 'processing'
              AND updated_at < now() - interval '5 minutes'
            "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("reclaim stale social jobs failed".into()))?;

        let rows = sqlx::query(
            r#"
            WITH picked AS (
                SELECT id
                FROM jobs
                WHERE job_type IN ('publish_social_post', 'poll_ig_container')
                  AND status = 'pending'
                  AND run_at <= now()
                ORDER BY run_at ASC, created_at ASC
                LIMIT $1
                FOR UPDATE SKIP LOCKED
            )
            UPDATE jobs j
            SET status = 'processing',
                attempts = j.attempts + 1,
                updated_at = now()
            FROM picked
            WHERE j.id = picked.id
            RETURNING j.id, j.job_type, j.attempts, j.max_attempts, j.payload
            "#,
        )
        .bind(limit)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("claim social jobs query failed".into()))?;

        let mut claimed = Vec::with_capacity(rows.len());
        for r in rows {
            let payload: serde_json::Value = r.get("payload");
            let Some(post_id) = payload
                .get("post_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            let Some(master_id) = payload
                .get("master_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            let target_id = payload
                .get("target_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());

            // Атомарно переводим захваченные посты и цели в 'publishing',
            // чтобы параллельный cancel_post (запрещающий отмену publishing) не вступил в гонку с воркером.
            sqlx::query(
                "UPDATE social_posts SET status = 'publishing', updated_at = now() WHERE id = $1 AND master_id = $2 AND status = 'scheduled'",
            )
            .bind(post_id)
            .bind(master_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark claimed post publishing failed".into()))?;

            if let Some(tid) = target_id {
                sqlx::query(
                    "UPDATE social_post_targets SET status = 'publishing', updated_at = now() WHERE id = $1 AND master_id = $2 AND status = 'scheduled'",
                )
                .bind(tid)
                .bind(master_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark claimed target publishing failed".into()))?;
            }

            claimed.push(ClaimedSocialJob {
                job_id: r.get("id"),
                job_type: r.get("job_type"),
                attempts: r.get("attempts"),
                max_attempts: r.get("max_attempts"),
                post_id,
                target_id,
                master_id: MasterId(master_id),
            });
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("claim social jobs commit failed".into()))?;
        Ok(claimed)
    }

    async fn mark_social_job_discarded(
        &self,
        job_id: Uuid,
        reason: &str,
    ) -> Result<(), DomainError> {
        let safe_reason: String = reason.chars().take(120).collect();
        sqlx::query(
            "UPDATE jobs SET status = 'done', last_error_code = $2, updated_at = now() WHERE id = $1",
        )
        .bind(job_id)
        .bind(safe_reason)
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("discard social job failed".into()))?;
        Ok(())
    }

    async fn load_post_internal(&self, post_id: Uuid) -> Result<Option<SocialPost>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, master_id, title, body, status, scheduled_at,
                   publish_to_clients, client_target_qr_id, client_announcement_id,
                   media_ids, created_by_agent, created_at, updated_at, published_at
            FROM social_posts
            WHERE id = $1
            "#,
        )
        .bind(post_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("load social post internal failed".into()))?;
        Ok(self.hydrate_posts(rows).await?.into_iter().next())
    }

    async fn mark_target_container_pending(
        &self,
        job_id: Uuid,
        target_id: Uuid,
        container_id: &str,
        poll_after_secs: i64,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark ig container tx failed".into()))?;

        let post_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE social_post_targets
            SET status = 'awaiting_container',
                external_container_id = $2,
                updated_at = now()
            WHERE id = $1
            RETURNING post_id
            "#,
        )
        .bind(target_id)
        .bind(container_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update ig container status failed".into()))?;

        let next_run = Utc::now() + Duration::seconds(poll_after_secs.clamp(0, 60));
        sqlx::query(
            r#"
            UPDATE jobs
            SET job_type = 'poll_ig_container',
                status = 'pending',
                max_attempts = 15,
                run_at = $2,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(job_id)
        .bind(next_run)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("reschedule ig poll job failed".into()))?;

        if let Some(pid) = post_id {
            Self::recompute_post_status_and_enqueue_purge(&mut tx, pid).await?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("mark ig container commit failed".into()))?;
        Ok(())
    }

    async fn mark_target_published(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        target_id: Uuid,
        external_post_id: &str,
        external_url: Option<&str>,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark target published tx failed".into()))?;

        sqlx::query(
            r#"
            UPDATE social_post_targets
            SET status = 'published',
                external_post_id = $2,
                external_url = $3,
                error_message = NULL,
                published_at = now(),
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(target_id)
        .bind(external_post_id)
        .bind(external_url)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update target published failed".into()))?;

        sqlx::query("UPDATE jobs SET status = 'done', last_error_code = NULL, updated_at = now() WHERE id = $1")
            .bind(job_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark social job done failed".into()))?;

        Self::recompute_post_status_and_enqueue_purge(&mut tx, post_id).await?;
        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("mark target published commit failed".into()))?;
        Ok(())
    }

    async fn mark_target_failed(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        target_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_message: &str,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark target failed tx failed".into()))?;

        let safe_err: String = error_message.chars().take(320).collect();
        let should_retry = attempts < max_attempts;
        if should_retry {
            let backoff_secs = 15i64 * (1i64 << (attempts.clamp(1, 5) - 1));
            sqlx::query(
                r#"
                UPDATE jobs
                SET status = 'pending',
                    run_at = now() + ($2 || ' seconds')::interval,
                    last_error_code = $3,
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(job_id)
            .bind(backoff_secs.to_string())
            .bind(&safe_err)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("retry social job failed".into()))?;

            sqlx::query(
                "UPDATE social_post_targets SET error_message = $2, updated_at = now() WHERE id = $1",
            )
            .bind(target_id)
            .bind(&safe_err)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("update target retry err failed".into()))?;

            tx.commit()
                .await
                .map_err(|_| DomainError::Internal("retry target commit failed".into()))?;
            return Ok(true);
        }

        sqlx::query(
            "UPDATE jobs SET status = 'failed', last_error_code = $2, updated_at = now() WHERE id = $1",
        )
        .bind(job_id)
        .bind(&safe_err)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("fail social job failed".into()))?;

        sqlx::query(
            "UPDATE social_post_targets SET status = 'failed', error_message = $2, updated_at = now() WHERE id = $1",
        )
        .bind(target_id)
        .bind(&safe_err)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("fail target row failed".into()))?;

        Self::recompute_post_status_and_enqueue_purge(&mut tx, post_id).await?;
        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("fail target commit failed".into()))?;
        Ok(false)
    }

    async fn mark_client_broadcast_done(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        announcement_id: Uuid,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark client broadcast done tx failed".into()))?;

        sqlx::query(
            "UPDATE social_posts SET client_announcement_id = $2, updated_at = now() WHERE id = $1",
        )
        .bind(post_id)
        .bind(announcement_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("link client_announcement_id failed".into()))?;

        sqlx::query("UPDATE jobs SET status = 'done', last_error_code = NULL, updated_at = now() WHERE id = $1")
            .bind(job_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark client broadcast job done failed".into()))?;

        Self::recompute_post_status_and_enqueue_purge(&mut tx, post_id).await?;
        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("mark client broadcast commit failed".into()))?;
        Ok(())
    }

    async fn mark_client_broadcast_failed(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark client broadcast fail tx failed".into()))?;

        let should_retry = attempts < max_attempts;
        if should_retry {
            let backoff_secs = 20i64 * (1i64 << (attempts.clamp(1, 5) - 1));
            sqlx::query(
                "UPDATE jobs SET status = 'pending', run_at = now() + ($2 || ' seconds')::interval, last_error_code = $3, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(backoff_secs.to_string())
            .bind(error_code)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("retry client broadcast failed".into()))?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = 'failed', last_error_code = $2, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(error_code)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("fail client broadcast job failed".into()))?;
            Self::recompute_post_status_and_enqueue_purge(&mut tx, post_id).await?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("client broadcast fail commit failed".into()))?;
        Ok(should_retry)
    }
}

fn row_to_account(r: &sqlx::postgres::PgRow) -> SocialAccount {
    SocialAccount {
        id: r.get("id"),
        master_id: MasterId(r.get("master_id")),
        platform: SocialPlatform::parse(r.get::<String, _>("platform").as_str())
            .unwrap_or(SocialPlatform::TelegramChannel),
        display_name: r.get("display_name"),
        external_id: r.get("external_id"),
        has_secondary_token: r.get("has_secondary_token"),
        token_expires_at: r.get("token_expires_at"),
        is_active: r.get("is_active"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

fn row_to_media(r: &sqlx::postgres::PgRow) -> SocialMediaAsset {
    SocialMediaAsset {
        id: r.get("id"),
        master_id: MasterId(r.get("master_id")),
        s3_key: r.get("s3_key"),
        public_url: r.get("public_url"),
        mime_type: r.get("mime_type"),
        media_kind: SocialMediaKind::parse(r.get::<String, _>("media_kind").as_str())
            .unwrap_or(SocialMediaKind::Image),
        size_bytes: r.get("size_bytes"),
        width: r.get("width"),
        height: r.get("height"),
        duration_sec: r.get("duration_sec"),
        is_uploaded: r.get("is_uploaded"),
        expires_at: r.get("expires_at"),
        deleted_at: r.get("deleted_at"),
        created_at: r.get("created_at"),
    }
}

fn row_to_target(r: &sqlx::postgres::PgRow) -> SocialPostTarget {
    SocialPostTarget {
        id: r.get("id"),
        post_id: r.get("post_id"),
        social_account_id: r.get("social_account_id"),
        account_display_name: r.get("account_display_name"),
        platform: SocialPlatform::parse(r.get::<String, _>("platform").as_str())
            .unwrap_or(SocialPlatform::TelegramChannel),
        post_kind: SocialPostKind::parse(r.get::<String, _>("post_kind").as_str())
            .unwrap_or(SocialPostKind::Post),
        caption_override: r.get("caption_override"),
        story_link_url: r.get("story_link_url"),
        status: SocialTargetStatus::parse(r.get::<String, _>("status").as_str())
            .unwrap_or(SocialTargetStatus::Draft),
        external_container_id: r.get("external_container_id"),
        external_post_id: r.get("external_post_id"),
        external_url: r.get("external_url"),
        error_message: r.get("error_message"),
        published_at: r.get("published_at"),
    }
}
