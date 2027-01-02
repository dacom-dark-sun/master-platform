use async_trait::async_trait;
use chrono::Utc;
use master_platform_domain::identity::ConsentType;
use master_platform_domain::operator::{
    AbuseReason, AbuseReport, AbuseReportPage, AbuseReportStatus, AnonymizeUserResult,
    ApiTokenMeta, AuditLogEntry, AuditLogPage, ClaimedPurgeMediaJob, FailedJobSummary,
    JobsHealthSummary, ModeratedMasterSummary, OperatorCursor, OperatorRepoPort,
};
use master_platform_domain::{DomainError, MasterId, UserId};
use serde_json::json;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PgOperatorRepo {
    pool: PgPool,
}

impl PgOperatorRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl OperatorRepoPort for PgOperatorRepo {
    async fn create_abuse_report(
        &self,
        reporter_user_id: UserId,
        target_master_id: MasterId,
        announcement_id: Option<Uuid>,
        reason: AbuseReason,
        details: &str,
    ) -> Result<AbuseReport, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("abuse report tx begin failed".into()))?;

        let master_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM masters WHERE id = $1)")
                .bind(target_master_id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("master exists check failed".into()))?;
        if !master_exists {
            return Err(DomainError::NotFound("Мастер не найден".into()));
        }

        if let Some(ann_id) = announcement_id {
            let ann_matches: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM announcements WHERE id = $1 AND master_id = $2)",
            )
            .bind(ann_id)
            .bind(target_master_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("announcement lookup failed".into()))?;
            if !ann_matches {
                return Err(DomainError::Validation(
                    "Указанный анонс не относится к выбранному мастеру".into(),
                ));
            }
        }

        let report_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO abuse_reports (
                id, reporter_user_id, target_master_id, announcement_id, reason, details, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'open')
            "#,
        )
        .bind(report_id)
        .bind(reporter_user_id.0)
        .bind(target_master_id.0)
        .bind(announcement_id)
        .bind(reason.as_str())
        .bind(details)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("insert abuse report failed".into()))?;

        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, action, target_type, target_id, outcome, meta)
            VALUES ($1, $2, 'abuse_report.created', 'abuse_report', $3, 'success', $4)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(reporter_user_id.0)
        .bind(report_id)
        .bind(json!({ "reason": reason.as_str(), "target_master_id": target_master_id.0 }))
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("audit abuse report failed".into()))?;

        let row = sqlx::query(
            r#"
            SELECT r.id, r.reporter_user_id, r.target_master_id,
                   m.slug AS target_master_slug, m.display_name AS target_master_name,
                   m.is_blocked AS target_master_blocked,
                   m.is_broadcasts_blocked AS target_master_broadcasts_blocked,
                   r.announcement_id, r.reason, r.details, r.status,
                   r.resolution_note, r.resolved_by_user_id, r.created_at, r.resolved_at
            FROM abuse_reports r
            JOIN masters m ON m.id = r.target_master_id
            WHERE r.id = $1
            "#,
        )
        .bind(report_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("fetch created abuse report failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("abuse report tx commit failed".into()))?;

        row_to_abuse_report(&row)
    }

    async fn list_abuse_reports(
        &self,
        status: Option<AbuseReportStatus>,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AbuseReportPage, DomainError> {
        let fetch_limit = limit + 1;
        let status_str = status.map(|s| s.as_str());
        let rows = if let Some(cur) = cursor {
            sqlx::query(
                r#"
                SELECT r.id, r.reporter_user_id, r.target_master_id,
                       m.slug AS target_master_slug, m.display_name AS target_master_name,
                       m.is_blocked AS target_master_blocked,
                       m.is_broadcasts_blocked AS target_master_broadcasts_blocked,
                       r.announcement_id, r.reason, r.details, r.status,
                       r.resolution_note, r.resolved_by_user_id, r.created_at, r.resolved_at
                FROM abuse_reports r
                JOIN masters m ON m.id = r.target_master_id
                WHERE ($1::text IS NULL OR r.status = $1)
                  AND (r.created_at, r.id) < ($2, $3)
                ORDER BY r.created_at DESC, r.id DESC
                LIMIT $4
                "#,
            )
            .bind(status_str)
            .bind(cur.created_at)
            .bind(cur.id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list abuse reports failed".into()))?
        } else {
            sqlx::query(
                r#"
                SELECT r.id, r.reporter_user_id, r.target_master_id,
                       m.slug AS target_master_slug, m.display_name AS target_master_name,
                       m.is_blocked AS target_master_blocked,
                       m.is_broadcasts_blocked AS target_master_broadcasts_blocked,
                       r.announcement_id, r.reason, r.details, r.status,
                       r.resolution_note, r.resolved_by_user_id, r.created_at, r.resolved_at
                FROM abuse_reports r
                JOIN masters m ON m.id = r.target_master_id
                WHERE ($1::text IS NULL OR r.status = $1)
                ORDER BY r.created_at DESC, r.id DESC
                LIMIT $2
                "#,
            )
            .bind(status_str)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list abuse reports failed".into()))?
        };

        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            items.push(row_to_abuse_report(row)?);
        }
        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|r| OperatorCursor {
                created_at: r.created_at,
                id: r.id,
            })
        } else {
            None
        };
        Ok(AbuseReportPage { items, next_cursor })
    }

    async fn resolve_abuse_report(
        &self,
        report_id: Uuid,
        operator_user_id: UserId,
        status: AbuseReportStatus,
        resolution_note: &str,
        block_storefront: bool,
        block_broadcasts: bool,
    ) -> Result<AbuseReport, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("resolve report tx begin failed".into()))?;

        let existing_status: Option<String> = sqlx::query_scalar(
            "SELECT status FROM abuse_reports WHERE id = $1 FOR UPDATE",
        )
        .bind(report_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("lock abuse report failed".into()))?;

        match existing_status.as_deref() {
            None => return Err(DomainError::NotFound("Жалоба не найдена".into())),
            Some("open") => {}
            Some(_) => {
                return Err(DomainError::Conflict(
                    "Жалоба уже рассмотрена оператором".into(),
                ));
            }
        }

        let target_master_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE abuse_reports
            SET status = $2,
                resolution_note = $3,
                resolved_by_user_id = $4,
                resolved_at = now()
            WHERE id = $1 AND status = 'open'
            RETURNING target_master_id
            "#,
        )
        .bind(report_id)
        .bind(status.as_str())
        .bind(resolution_note)
        .bind(operator_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update abuse report failed".into()))?;

        let Some(master_id) = target_master_id else {
            return Err(DomainError::Conflict(
                "Жалоба уже рассмотрена оператором".into(),
            ));
        };

        if block_storefront || block_broadcasts {
            sqlx::query(
                r#"
                UPDATE masters
                SET is_blocked = CASE WHEN $2 THEN TRUE ELSE is_blocked END,
                    is_published = CASE WHEN $2 THEN FALSE ELSE is_published END,
                    is_broadcasts_blocked = CASE WHEN $3 THEN TRUE ELSE is_broadcasts_blocked END,
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(master_id)
            .bind(block_storefront)
            .bind(block_broadcasts)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("apply report moderation failed".into()))?;
        }

        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, action, target_type, target_id, outcome, meta)
            VALUES ($1, $2, 'operator.report_resolved', 'abuse_report', $3, 'success', $4)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(operator_user_id.0)
        .bind(report_id)
        .bind(json!({
            "status": status.as_str(),
            "master_id": master_id,
            "block_storefront": block_storefront,
            "block_broadcasts": block_broadcasts
        }))
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("audit resolve report failed".into()))?;

        let row = sqlx::query(
            r#"
            SELECT r.id, r.reporter_user_id, r.target_master_id,
                   m.slug AS target_master_slug, m.display_name AS target_master_name,
                   m.is_blocked AS target_master_blocked,
                   m.is_broadcasts_blocked AS target_master_broadcasts_blocked,
                   r.announcement_id, r.reason, r.details, r.status,
                   r.resolution_note, r.resolved_by_user_id, r.created_at, r.resolved_at
            FROM abuse_reports r
            JOIN masters m ON m.id = r.target_master_id
            WHERE r.id = $1
            "#,
        )
        .bind(report_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("fetch resolved report failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("resolve report tx commit failed".into()))?;

        row_to_abuse_report(&row)
    }

    async fn moderate_master(
        &self,
        master_id: MasterId,
        operator_user_id: UserId,
        is_blocked: Option<bool>,
        is_broadcasts_blocked: Option<bool>,
        note: &str,
    ) -> Result<ModeratedMasterSummary, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("moderate master tx begin failed".into()))?;

        let row = sqlx::query(
            r#"
            UPDATE masters
            SET is_blocked = COALESCE($2, is_blocked),
                is_published = CASE WHEN $2 = TRUE THEN FALSE ELSE is_published END,
                is_broadcasts_blocked = COALESCE($3, is_broadcasts_blocked),
                updated_at = now()
            WHERE id = $1
            RETURNING id, slug, display_name, is_blocked, is_broadcasts_blocked
            "#,
        )
        .bind(master_id.0)
        .bind(is_blocked)
        .bind(is_broadcasts_blocked)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update master moderation failed".into()))?;

        let Some(r) = row else {
            return Err(DomainError::NotFound("Мастер не найден".into()));
        };

        let summary = ModeratedMasterSummary {
            master_id: MasterId(r.get("id")),
            slug: r.get("slug"),
            display_name: r.get("display_name"),
            is_blocked: r.get("is_blocked"),
            is_broadcasts_blocked: r.get("is_broadcasts_blocked"),
        };

        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, action, target_type, target_id, outcome, meta)
            VALUES ($1, $2, 'operator.master_moderated', 'master', $3, 'success', $4)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(operator_user_id.0)
        .bind(master_id.0)
        .bind(json!({
            "is_blocked": summary.is_blocked,
            "is_broadcasts_blocked": summary.is_broadcasts_blocked,
            "has_note": !note.is_empty()
        }))
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("audit moderate master failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("moderate master tx commit failed".into()))?;

        Ok(summary)
    }

    async fn anonymize_user_pdn_152fz(
        &self,
        target_user_id: UserId,
        actor_user_id: UserId,
        is_self_deletion: bool,
    ) -> Result<AnonymizeUserResult, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("pdn anonymize tx begin failed".into()))?;

        let user_row = sqlx::query(
            "SELECT id, email, phone, role FROM users WHERE id = $1 FOR UPDATE",
        )
        .bind(target_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("lock user for pdn deletion failed".into()))?;

        let Some(u) = user_row else {
            return Err(DomainError::NotFound("Пользователь не найден".into()));
        };

        let role: String = u.get("role");
        let old_email: Option<String> = u.get("email");
        let old_phone: Option<String> = u.get("phone");
        if role == "operator" {
            return Err(DomainError::Forbidden(
                "Учётная запись оператора не может быть удалена через веб-интерфейс".into(),
            ));
        }

        // 1. Отзыв всех сессий и API-токенов.
        let revoked_sessions_count = sqlx::query(
            "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(target_user_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("revoke user sessions failed".into()))?
        .rows_affected() as i64;

        let revoked_tokens_count = sqlx::query(
            "UPDATE api_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(target_user_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("revoke user api tokens failed".into()))?
        .rows_affected() as i64;

        sqlx::query("UPDATE api_tokens SET name = 'Удалённый токен' WHERE user_id = $1")
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("scrub user api token names failed".into()))?;

        // 2. Удаление внешних связок OAuth, одноразовых OTP, каналов уведомлений, токенов привязки и отписок.
        sqlx::query("DELETE FROM auth_identities WHERE user_id = $1")
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("delete auth identities failed".into()))?;

        if let Some(em) = &old_email {
            sqlx::query("DELETE FROM email_otps WHERE user_id = $1 OR email = $2")
                .bind(target_user_id.0)
                .bind(em)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("delete email otps failed".into()))?;
        } else {
            sqlx::query("DELETE FROM email_otps WHERE user_id = $1")
                .bind(target_user_id.0)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("delete email otps failed".into()))?;
        }

        sqlx::query("DELETE FROM notification_channels WHERE user_id = $1")
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("delete notification channels failed".into()))?;

        sqlx::query("DELETE FROM channel_bind_tokens WHERE user_id = $1")
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("delete bind tokens failed".into()))?;

        sqlx::query("DELETE FROM client_unsubscribes WHERE user_id = $1")
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("delete unsubscribes failed".into()))?;

        // 3. Обезличивание записи пользователя.
        sqlx::query(
            r#"
            UPDATE users
            SET display_name = 'Удалённый пользователь',
                email = NULL,
                email_verified_at = NULL,
                phone = NULL,
                is_blocked = TRUE,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(target_user_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("anonymize users row failed".into()))?;

        // 3.5. Собираем ссылки на загруженные пользователем медиафайлы (чеки оплаты и фото-референсы)
        // со строгой проверкой принадлежности: удаляем/ставим в purge_media только файлы этого мастера
        // (masters/{master_id}/...), не используемые в каталогах, профилях и чужих заказах.
        let order_media_rows = sqlx::query(
            "SELECT master_id, reference_photos, payment_receipt_url FROM orders WHERE client_user_id = $1",
        )
        .bind(target_user_id.0)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("collect client order media failed".into()))?;

        let mut local_media_pairs: Vec<(Uuid, Uuid)> = Vec::new();
        let mut candidate_s3_urls: Vec<(Uuid, String)> = Vec::new();
        for row in order_media_rows {
            let order_master_id: Uuid = row.get("master_id");
            if let Some(receipt) = row.get::<Option<String>, _>("payment_receipt_url") {
                if let Some(id) = extract_local_media_uuid(&receipt) {
                    local_media_pairs.push((id, order_master_id));
                } else if url_belongs_to_master_s3(&receipt, order_master_id) {
                    candidate_s3_urls.push((order_master_id, receipt));
                }
            }
            let refs: serde_json::Value = row.get("reference_photos");
            if let Some(arr) = refs.as_array() {
                for item in arr {
                    if let Some(url) = item.as_str() {
                        if let Some(id) = extract_local_media_uuid(url) {
                            local_media_pairs.push((id, order_master_id));
                        } else if url_belongs_to_master_s3(url, order_master_id) {
                            candidate_s3_urls.push((order_master_id, url.to_string()));
                        }
                    }
                }
            }
        }
        for (media_id, order_master_id) in local_media_pairs {
            let id_pattern = format!("%/api/v1/media/{media_id}%");
            sqlx::query(
                r#"
                DELETE FROM media_assets ma
                WHERE ma.id = $1
                  AND ma.master_id = $2
                  AND NOT EXISTS (
                      SELECT 1 FROM masters m
                      WHERE m.id = $2 AND (m.avatar_url LIKE $3 OR m.payment_qr_url LIKE $3)
                  )
                  AND NOT EXISTS (
                      SELECT 1 FROM catalog_items ci
                      WHERE ci.master_id = $2 AND ci.photos::text LIKE $3
                  )
                  AND NOT EXISTS (
                      SELECT 1 FROM orders o
                      WHERE o.client_user_id <> $4
                        AND (o.payment_receipt_url LIKE $3 OR o.reference_photos::text LIKE $3)
                  )
                "#,
            )
            .bind(media_id)
            .bind(order_master_id)
            .bind(&id_pattern)
            .bind(target_user_id.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("delete client media asset failed".into()))?;
        }

        let mut media_urls_to_purge: Vec<String> = Vec::new();
        for (order_master_id, url) in candidate_s3_urls {
            let referenced_elsewhere: bool = sqlx::query_scalar(
                r#"
                SELECT (
                    EXISTS (
                        SELECT 1 FROM masters m
                        WHERE m.id = $1 AND (m.avatar_url = $2 OR m.payment_qr_url = $2)
                    )
                    OR EXISTS (
                        SELECT 1 FROM catalog_items ci
                        WHERE ci.master_id = $1 AND ci.photos @> to_jsonb($2::text)
                    )
                    OR EXISTS (
                        SELECT 1 FROM orders o
                        WHERE o.client_user_id <> $3
                          AND (o.payment_receipt_url = $2 OR o.reference_photos @> to_jsonb($2::text))
                    )
                )
                "#,
            )
            .bind(order_master_id)
            .bind(&url)
            .bind(target_user_id.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("verify s3 media ownership failed".into()))?;
            if !referenced_elsewhere {
                media_urls_to_purge.push(url);
            }
        }

        // Собираем S3-URL аватара, QR-оплаты и фото каталога, если у пользователя есть собственный профиль мастера.
        let master_media_row = sqlx::query(
            "SELECT id, avatar_url, payment_qr_url FROM masters WHERE user_id = $1 FOR UPDATE",
        )
        .bind(target_user_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("collect master media failed".into()))?;

        if let Some(m_row) = &master_media_row {
            let mid: Uuid = m_row.get("id");
            for col in ["avatar_url", "payment_qr_url"] {
                if let Some(url) = m_row.get::<Option<String>, _>(col) {
                    if extract_local_media_uuid(&url).is_none()
                        && url_belongs_to_master_s3(&url, mid)
                    {
                        media_urls_to_purge.push(url);
                    }
                }
            }
            let item_photo_rows =
                sqlx::query("SELECT photos FROM catalog_items WHERE master_id = $1")
                    .bind(mid)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(|_| DomainError::Internal("collect catalog photos failed".into()))?;
            for pr in item_photo_rows {
                let photos: serde_json::Value = pr.get("photos");
                if let Some(arr) = photos.as_array() {
                    for item in arr {
                        if let Some(url) = item.as_str() {
                            if extract_local_media_uuid(url).is_none()
                                && url_belongs_to_master_s3(url, mid)
                            {
                                media_urls_to_purge.push(url.to_string());
                            }
                        }
                    }
                }
            }
        }

        // 4. Если у пользователя была витрина мастера — скрываем её, заменяем slug, удаляем медиафайлы и очищаем ПДн.
        let owned_master_id: Option<Uuid> = if let Some(m_row) = &master_media_row {
            let mid: Uuid = m_row.get("id");
            let deleted_slug = format!("deleted-{}", &mid.simple().to_string()[..12]);
            sqlx::query(
                r#"
                UPDATE masters
                SET slug = $2,
                    display_name = 'Удалённая мастерская',
                    specialty = '',
                    bio = '',
                    city = '',
                    avatar_url = NULL,
                    is_published = FALSE,
                    is_indexed = FALSE,
                    is_blocked = TRUE,
                    is_broadcasts_blocked = TRUE,
                    payment_sbp_phone = NULL,
                    payment_card_hint = NULL,
                    payment_qr_url = NULL,
                    payment_link = NULL,
                    payment_note = '',
                    pickup_address = '',
                    pickup_schedule = '',
                    pickup_contact = '',
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(mid)
            .bind(&deleted_slug)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize master profile failed".into()))?;
            Some(mid)
        } else {
            None
        };

        if let Some(mid) = owned_master_id {
            // E10 152-ФЗ: немедленно отзываем все подключённые соцсети (зашифрованные токены) и очищаем тексты постов.
            sqlx::query("DELETE FROM social_accounts WHERE master_id = $1")
                .bind(mid)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("delete social accounts failed".into()))?;

            sqlx::query(
                r#"
                UPDATE social_post_targets
                SET caption_override = NULL,
                    story_link_url = NULL,
                    external_url = NULL,
                    status = 'cancelled',
                    updated_at = now()
                WHERE master_id = $1
                "#,
            )
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize social targets failed".into()))?;

            sqlx::query(
                r#"
                UPDATE social_posts
                SET title = 'Удалённая публикация',
                    body = '',
                    status = 'cancelled',
                    updated_at = now()
                WHERE master_id = $1
                "#,
            )
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize social posts failed".into()))?;

            sqlx::query(
                r#"
                UPDATE jobs
                SET status = 'done', last_error_code = 'USER_ANONYMIZED', updated_at = now()
                WHERE job_type IN ('publish_social_post', 'poll_ig_container')
                  AND status = 'pending'
                  AND payload->>'master_id' = $1
                "#,
            )
            .bind(mid.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("cancel master social jobs failed".into()))?;

            // Атомарно помечаем social_media_assets удалёнными и ставим durable outbox purge_social_media в jobs.
            let purged_social_rows = sqlx::query(
                r#"
                UPDATE social_media_assets
                SET deleted_at = now(), expires_at = now()
                WHERE master_id = $1 AND deleted_at IS NULL
                RETURNING id, s3_key, public_url
                "#,
            )
            .bind(mid)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("expire social media assets failed".into()))?;

            for sr in purged_social_rows {
                let asset_id: Uuid = sr.get("id");
                let s3_key: String = sr.get("s3_key");
                let public_url: String = sr.get("public_url");
                sqlx::query(
                    r#"
                    INSERT INTO jobs (id, job_type, status, run_at, attempts, max_attempts, dedup_key, payload)
                    VALUES ($1, 'purge_social_media', 'pending', now(), 0, 5, $2, $3)
                    ON CONFLICT (dedup_key) DO NOTHING
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(format!("purge-social-media:{asset_id}"))
                .bind(json!({
                    "asset_id": asset_id,
                    "s3_key": s3_key,
                    "public_url": public_url
                }))
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("enqueue 152fz social media purge failed".into()))?;
            }

            sqlx::query("DELETE FROM media_assets WHERE master_id = $1")
                .bind(mid)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("delete master media assets failed".into()))?;

            sqlx::query(
                r#"
                UPDATE catalog_items
                SET title = 'Удалённая позиция',
                    is_active = FALSE,
                    description = '',
                    duration_label = '',
                    photos = '[]'::jsonb,
                    updated_at = now()
                WHERE master_id = $1
                "#,
            )
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize master catalog failed".into()))?;

            sqlx::query(
                "UPDATE qr_codes SET label = 'Удалённый QR' WHERE master_id = $1",
            )
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize master qr_codes failed".into()))?;

            sqlx::query(
                r#"
                UPDATE announcements
                SET title = 'Удалённый анонс',
                    body = '[Удалено по запросу 152-ФЗ]',
                    target_qr_label = NULL
                WHERE master_id = $1
                "#,
            )
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize master announcements failed".into()))?;
        }

        // 5. Обезличивание CRM-карточек (привязанных по user_id и несвязанных офлайн-карточек по прежнему email/телефону)
        // и текстовых причин в bonus_ledger (числовые балансы и транзакции сохраняются).
        let anonymized_client_ids: Vec<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE master_clients
            SET display_name = 'Удалённый клиент',
                email = NULL,
                phone = NULL,
                notes = '',
                source_label = '',
                updated_at = now()
            WHERE user_id = $1
               OR (user_id IS NULL AND $2::text IS NOT NULL AND lower(email) = lower($2))
               OR (user_id IS NULL AND $3::text IS NOT NULL AND phone = $3)
            RETURNING id
            "#,
        )
        .bind(target_user_id.0)
        .bind(old_email.as_deref())
        .bind(old_phone.as_deref())
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("anonymize master_clients failed".into()))?;
        let anonymized_clients_count = anonymized_client_ids.len() as i64;

        if !anonymized_client_ids.is_empty() {
            sqlx::query(
                "UPDATE bonus_ledger SET reason = '[Удалено по запросу 152-ФЗ]' WHERE client_id = ANY($1)",
            )
            .bind(&anonymized_client_ids)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("anonymize bonus_ledger reasons failed".into()))?;
        }

        // 6. Обезличивание заказов (очищаем все текстовые поля и медиа, сохраняя суммы и статусы для учёта мастера).
        let anonymized_orders_count = sqlx::query(
            r#"
            UPDATE orders
            SET client_display_name = 'Удалённый клиент',
                delivery_address = '',
                delivery_tracking_number = '',
                pickup_note = '',
                client_comment = '',
                handover_note = '',
                reference_photos = '[]'::jsonb,
                payment_receipt_url = NULL,
                updated_at = now()
            WHERE client_user_id = $1
            "#,
        )
        .bind(target_user_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("anonymize orders failed".into()))?
        .rows_affected() as i64;

        // 6.5. Очищаем свободный текст жалоб, где пользователь выступал автором или целевым мастером.
        sqlx::query(
            r#"
            UPDATE abuse_reports
            SET details = '[Удалено по запросу 152-ФЗ]',
                resolution_note = ''
            WHERE reporter_user_id = $1
               OR ($2::uuid IS NOT NULL AND target_master_id = $2)
            "#,
        )
        .bind(target_user_id.0)
        .bind(owned_master_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("anonymize abuse reports failed".into()))?;

        // 6.6. Помещаем внешние S3-URL в долговечную outbox-очередь jobs (purge_media) В ТОЙ ЖЕ ТРАНЗАКЦИИ,
        // чтобы гарантировать удаление файлов из S3 даже при временном сетевом сбое.
        for (idx, url) in media_urls_to_purge.iter().enumerate() {
            let dedup_key = format!("purge_media:{}:{idx}:{}", target_user_id.0, Uuid::now_v7());
            sqlx::query(
                r#"
                INSERT INTO jobs (id, job_type, status, run_at, max_attempts, dedup_key, payload)
                VALUES ($1, 'purge_media', 'pending', now(), 10, $2, $3)
                ON CONFLICT (dedup_key) DO NOTHING
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(&dedup_key)
            .bind(json!({ "url": url }))
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("enqueue purge_media job failed".into()))?;
        }

        // 7. Неизменяемая фиксация в журнале согласий 152-ФЗ и журнале аудита API (без ПДн).
        let entry_point = if is_self_deletion {
            "pdn_152fz_self_deletion"
        } else {
            "pdn_152fz_operator_anonymization"
        };
        sqlx::query(
            r#"
            INSERT INTO consent_audit_log (id, user_id, consent_type, document_version, entry_point, granted)
            VALUES ($1, $2, $3, '152fz-2026-v1', $4, FALSE)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(target_user_id.0)
        .bind(ConsentType::Pdn152Fz.as_str())
        .bind(entry_point)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("record pdn deletion consent failed".into()))?;

        let action = if is_self_deletion {
            "pdn.self_deleted"
        } else {
            "pdn.user_anonymized"
        };
        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, action, target_type, target_id, outcome, meta)
            VALUES ($1, $2, $3, 'user', $4, 'success', $5)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(actor_user_id.0)
        .bind(action)
        .bind(target_user_id.0)
        .bind(json!({
            "anonymized_clients_count": anonymized_clients_count,
            "anonymized_orders_count": anonymized_orders_count,
            "revoked_sessions_count": revoked_sessions_count,
            "revoked_tokens_count": revoked_tokens_count
        }))
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("audit pdn anonymization failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("pdn anonymize tx commit failed".into()))?;

        Ok(AnonymizeUserResult {
            user_id: target_user_id,
            anonymized_clients_count,
            anonymized_orders_count,
            revoked_sessions_count,
            revoked_tokens_count,
            completed_at: Utc::now(),
            media_urls_to_purge,
        })
    }

    async fn get_jobs_health(&self) -> Result<JobsHealthSummary, DomainError> {
        let counts = sqlx::query(
            r#"
            SELECT status, COUNT(*) AS cnt
            FROM jobs
            GROUP BY status
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("jobs count query failed".into()))?;

        let mut pending = 0i64;
        let mut processing = 0i64;
        let mut done = 0i64;
        let mut failed = 0i64;
        for r in counts {
            let st: String = r.get("status");
            let cnt: i64 = r.get("cnt");
            match st.as_str() {
                "pending" => pending = cnt,
                "processing" => processing = cnt,
                "done" => done = cnt,
                "failed" => failed = cnt,
                _ => {}
            }
        }

        let recent_rows = sqlx::query(
            r#"
            SELECT id, job_type, attempts, max_attempts, last_error_code, updated_at
            FROM jobs
            WHERE status = 'failed'
            ORDER BY updated_at DESC, id DESC
            LIMIT 20
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("recent failed jobs query failed".into()))?;

        let recent_failed = recent_rows
            .into_iter()
            .map(|r| FailedJobSummary {
                id: r.get("id"),
                job_type: r.get("job_type"),
                attempts: r.get("attempts"),
                max_attempts: r.get("max_attempts"),
                last_error_code: r.get("last_error_code"),
                updated_at: r.get("updated_at"),
            })
            .collect();

        Ok(JobsHealthSummary {
            pending,
            processing,
            done,
            failed,
            recent_failed,
        })
    }

    async fn list_audit_log(
        &self,
        cursor: Option<OperatorCursor>,
        limit: i64,
    ) -> Result<AuditLogPage, DomainError> {
        let fetch_limit = limit + 1;
        let rows = if let Some(cur) = cursor {
            sqlx::query(
                r#"
                SELECT id, actor_user_id, api_token_id, action, target_type, target_id, outcome, created_at
                FROM api_audit_log
                WHERE (created_at, id) < ($1, $2)
                ORDER BY created_at DESC, id DESC
                LIMIT $3
                "#,
            )
            .bind(cur.created_at)
            .bind(cur.id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list audit log failed".into()))?
        } else {
            sqlx::query(
                r#"
                SELECT id, actor_user_id, api_token_id, action, target_type, target_id, outcome, created_at
                FROM api_audit_log
                ORDER BY created_at DESC, id DESC
                LIMIT $1
                "#,
            )
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list audit log failed".into()))?
        };

        let mut items: Vec<AuditLogEntry> = rows
            .into_iter()
            .map(|r| AuditLogEntry {
                id: r.get("id"),
                actor_user_id: r.get::<Option<Uuid>, _>("actor_user_id").map(UserId),
                api_token_id: r.get("api_token_id"),
                action: r.get("action"),
                target_type: r.get("target_type"),
                target_id: r.get("target_id"),
                outcome: r.get("outcome"),
                created_at: r.get("created_at"),
            })
            .collect();

        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|e| OperatorCursor {
                created_at: e.created_at,
                id: e.id,
            })
        } else {
            None
        };

        Ok(AuditLogPage { items, next_cursor })
    }

    async fn append_audit_log(
        &self,
        actor_user_id: Option<UserId>,
        api_token_id: Option<Uuid>,
        action: &str,
        target_type: &str,
        target_id: Option<Uuid>,
        outcome: &str,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, api_token_id, action, target_type, target_id, outcome)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(actor_user_id.map(|u| u.0))
        .bind(api_token_id)
        .bind(action)
        .bind(target_type)
        .bind(target_id)
        .bind(outcome)
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("append audit log failed".into()))?;
        Ok(())
    }

    async fn list_user_api_tokens(&self, user_id: UserId) -> Result<Vec<ApiTokenMeta>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, prefix, scopes, last_used_at, revoked_at, created_at
            FROM api_tokens
            WHERE user_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT 50
            "#,
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("list api tokens failed".into()))?;

        Ok(rows
            .into_iter()
            .map(|r| ApiTokenMeta {
                id: r.get("id"),
                name: r.get("name"),
                prefix: r.get("prefix"),
                scopes: r.get("scopes"),
                last_used_at: r.get("last_used_at"),
                revoked_at: r.get("revoked_at"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    async fn create_user_api_token(
        &self,
        user_id: UserId,
        name: &str,
        prefix: &str,
        token_hash: &str,
        scopes: &[String],
    ) -> Result<ApiTokenMeta, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("create api token tx begin failed".into()))?;

        // Атомарная сериализация выпуска токенов пользователя для защиты лимита от гонки.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("api_tokens_user:{}", user_id.0))
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("api token advisory lock failed".into()))?;

        let active_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM api_tokens WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id.0)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("count active api tokens failed".into()))?;
        if active_count >= 10 {
            return Err(DomainError::Validation(
                "Достигнут лимит активных API-токенов (10). Отзовите неиспользуемый токен".into(),
            ));
        }

        let token_id = Uuid::now_v7();
        let row = sqlx::query(
            r#"
            INSERT INTO api_tokens (id, user_id, name, prefix, token_hash, scopes)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, name, prefix, scopes, last_used_at, revoked_at, created_at
            "#,
        )
        .bind(token_id)
        .bind(user_id.0)
        .bind(name)
        .bind(prefix)
        .bind(token_hash)
        .bind(scopes)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("insert api token failed".into()))?;

        sqlx::query(
            r#"
            INSERT INTO api_audit_log (id, actor_user_id, api_token_id, action, target_type, target_id, outcome, meta)
            VALUES ($1, $2, $3, 'api_token.created', 'api_token', $3, 'success', $4)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(user_id.0)
        .bind(token_id)
        .bind(json!({ "scopes_count": scopes.len() }))
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("audit create api token failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("create api token tx commit failed".into()))?;

        Ok(ApiTokenMeta {
            id: row.get("id"),
            name: row.get("name"),
            prefix: row.get("prefix"),
            scopes: row.get("scopes"),
            last_used_at: row.get("last_used_at"),
            revoked_at: row.get("revoked_at"),
            created_at: row.get("created_at"),
        })
    }

    async fn revoke_user_api_token(
        &self,
        user_id: UserId,
        token_id: Uuid,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("revoke api token tx begin failed".into()))?;

        let updated = sqlx::query(
            "UPDATE api_tokens SET revoked_at = now() WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
        )
        .bind(token_id)
        .bind(user_id.0)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("revoke api token failed".into()))?
        .rows_affected();

        if updated > 0 {
            sqlx::query(
                r#"
                INSERT INTO api_audit_log (id, actor_user_id, api_token_id, action, target_type, target_id, outcome)
                VALUES ($1, $2, $3, 'api_token.revoked', 'api_token', $3, 'success')
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(user_id.0)
            .bind(token_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("audit revoke api token failed".into()))?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("revoke api token tx commit failed".into()))?;

        Ok(updated > 0)
    }

    async fn claim_purge_media_jobs(
        &self,
        limit: i64,
    ) -> Result<Vec<ClaimedPurgeMediaJob>, DomainError> {
        // Возвращаем в очередь зависшие в processing (старше 5 минут) задачи purge_media.
        sqlx::query(
            r#"
            UPDATE jobs
            SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'pending' END,
                run_at = now(),
                last_error_code = COALESCE(last_error_code, 'WORKER_TIMEOUT'),
                updated_at = now()
            WHERE job_type = 'purge_media'
              AND status = 'processing'
              AND updated_at < now() - interval '5 minutes'
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("reclaim stale purge_media jobs failed".into()))?;

        let rows = sqlx::query(
            r#"
            WITH next_jobs AS (
                SELECT id
                FROM jobs
                WHERE status = 'pending'
                  AND job_type = 'purge_media'
                  AND run_at <= now()
                ORDER BY run_at ASC, created_at ASC
                LIMIT $1
                FOR UPDATE SKIP LOCKED
            )
            UPDATE jobs j
            SET status = 'processing',
                attempts = j.attempts + 1,
                updated_at = now()
            FROM next_jobs
            WHERE j.id = next_jobs.id
            RETURNING j.id, j.attempts, j.max_attempts, j.payload
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("claim purge_media jobs failed".into()))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let job_id: Uuid = row.get("id");
            let attempts: i32 = row.get("attempts");
            let max_attempts: i32 = row.get("max_attempts");
            let payload: serde_json::Value = row.get("payload");
            if let Some(url) = payload.get("url").and_then(|v| v.as_str()) {
                out.push(ClaimedPurgeMediaJob {
                    job_id,
                    attempts,
                    max_attempts,
                    url: url.to_string(),
                });
            } else {
                let _ = sqlx::query(
                    "UPDATE jobs SET status = 'done', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&self.pool)
                .await;
            }
        }
        Ok(out)
    }

    async fn mark_purge_media_job_succeeded(&self, job_id: Uuid) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE jobs SET status = 'done', last_error_code = NULL, updated_at = now() WHERE id = $1",
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("mark purge_media job done failed".into()))?;
        Ok(())
    }

    async fn mark_purge_media_job_failed(
        &self,
        job_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError> {
        let will_retry = attempts < max_attempts;
        if will_retry {
            let exp = u32::try_from((attempts - 1).max(0)).unwrap_or(0).min(8);
            let delay_secs = 30i64.saturating_mul(1i64 << exp);
            sqlx::query(
                r#"
                UPDATE jobs
                SET status = 'pending',
                    run_at = now() + ($2::bigint * interval '1 second'),
                    last_error_code = $3,
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(job_id)
            .bind(delay_secs)
            .bind(error_code)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("reschedule purge_media job failed".into()))?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = 'failed', last_error_code = $2, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(error_code)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("mark purge_media job failed".into()))?;
        }
        Ok(will_retry)
    }
}

fn url_belongs_to_master_s3(url: &str, master_id: Uuid) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.contains("..") {
        return false;
    }
    let marker = format!("/masters/{master_id}/");
    trimmed.contains(&marker)
}

fn extract_local_media_uuid(url: &str) -> Option<Uuid> {
    let trimmed = url.trim();
    let suffix = trimmed
        .strip_prefix("/api/v1/media/")
        .or_else(|| trimmed.split("/api/v1/media/").nth(1))?;
    let id_part = suffix.split(['?', '#', '/']).next()?;
    Uuid::parse_str(id_part).ok()
}

fn row_to_abuse_report(row: &sqlx::postgres::PgRow) -> Result<AbuseReport, DomainError> {
    let reason_raw: String = row.get("reason");
    let status_raw: String = row.get("status");
    Ok(AbuseReport {
        id: row.get("id"),
        reporter_user_id: UserId(row.get("reporter_user_id")),
        target_master_id: MasterId(row.get("target_master_id")),
        target_master_slug: row.get("target_master_slug"),
        target_master_name: row.get("target_master_name"),
        target_master_blocked: row.get("target_master_blocked"),
        target_master_broadcasts_blocked: row.get("target_master_broadcasts_blocked"),
        announcement_id: row.get("announcement_id"),
        reason: AbuseReason::parse(&reason_raw)?,
        details: row.get("details"),
        status: AbuseReportStatus::parse(&status_raw)?,
        resolution_note: row.get("resolution_note"),
        resolved_by_user_id: row.get::<Option<Uuid>, _>("resolved_by_user_id").map(UserId),
        created_at: row.get("created_at"),
        resolved_at: row.get("resolved_at"),
    })
}
