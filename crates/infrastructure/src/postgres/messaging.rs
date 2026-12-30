use async_trait::async_trait;
use chrono::{DateTime, Utc};
use master_platform_domain::messaging::{
    Announcement, AnnouncementCursor, AnnouncementPage, AnnouncementQuota, ChannelType,
    ClaimedDeliveryJob, ClientAnnouncementItem, ClientAnnouncementPage, CreatedAnnouncementBatch,
    MessagingRepoPort, NotificationChannelState, WebPushSubscriptionInput,
    WEEKLY_ANNOUNCEMENT_LIMIT,
};
use master_platform_domain::{DomainError, MasterId, UserId};
use serde_json::json;
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct PgMessagingRepo {
    pool: PgPool,
}

impl PgMessagingRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn compute_quota_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        master_id: MasterId,
    ) -> Result<AnnouncementQuota, DomainError> {
        let used: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM announcements
            WHERE master_id = $1
              AND created_at >= now() - interval '7 days'
            "#,
        )
        .bind(master_id.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(|_| DomainError::Internal("quota query failed".into()))?;

        let used_i32 = i32::try_from(used).unwrap_or(i32::MAX);
        let remaining = (WEEKLY_ANNOUNCEMENT_LIMIT - used_i32).max(0);
        Ok(AnnouncementQuota {
            used_this_week: used_i32,
            weekly_limit: WEEKLY_ANNOUNCEMENT_LIMIT,
            remaining_this_week: remaining,
        })
    }

    async fn compute_quota_pool(&self, master_id: MasterId) -> Result<AnnouncementQuota, DomainError> {
        let used: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM announcements
            WHERE master_id = $1
              AND created_at >= now() - interval '7 days'
            "#,
        )
        .bind(master_id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("quota pool query failed".into()))?;

        let used_i32 = i32::try_from(used).unwrap_or(i32::MAX);
        let remaining = (WEEKLY_ANNOUNCEMENT_LIMIT - used_i32).max(0);
        Ok(AnnouncementQuota {
            used_this_week: used_i32,
            weekly_limit: WEEKLY_ANNOUNCEMENT_LIMIT,
            remaining_this_week: remaining,
        })
    }
}

#[async_trait]
impl MessagingRepoPort for PgMessagingRepo {
    async fn list_channels(
        &self,
        user_id: UserId,
    ) -> Result<Vec<NotificationChannelState>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT channel_type, is_enabled, verified_at, updated_at,
                   (external_chat_id IS NOT NULL OR push_endpoint IS NOT NULL OR channel_type = 'email') AS has_target
            FROM notification_channels
            WHERE user_id = $1
            "#,
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("list notification channels failed".into()))?;

        let email_verified: bool = sqlx::query_scalar(
            r#"
            SELECT (email IS NOT NULL AND email_verified_at IS NOT NULL)
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("check email verified failed".into()))?
        .unwrap_or(false);

        let mut map: HashMap<ChannelType, NotificationChannelState> = HashMap::new();
        for row in rows {
            let raw_type: String = row.get("channel_type");
            if let Ok(ch) = ChannelType::parse(&raw_type) {
                let verified_at: Option<DateTime<Utc>> = row.get("verified_at");
                let has_target: bool = row.get("has_target");
                let is_connected = match ch {
                    ChannelType::Email => email_verified,
                    _ => has_target && verified_at.is_some(),
                };
                map.insert(
                    ch,
                    NotificationChannelState {
                        channel_type: ch,
                        is_connected,
                        is_enabled: row.get::<bool, _>("is_enabled") && is_connected,
                        verified_at,
                        updated_at: Some(row.get("updated_at")),
                    },
                );
            }
        }

        let mut result = Vec::with_capacity(5);
        for ch in ChannelType::all() {
            if let Some(state) = map.remove(&ch) {
                result.push(state);
            } else {
                result.push(NotificationChannelState {
                    channel_type: ch,
                    is_connected: ch == ChannelType::Email && email_verified,
                    is_enabled: false,
                    verified_at: None,
                    updated_at: None,
                });
            }
        }
        Ok(result)
    }

    async fn create_bind_token(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("bind token tx begin failed".into()))?;

        // Отзываем предыдущие неиспользованные токены этого канала и чистим устаревшие.
        sqlx::query(
            r#"
            UPDATE channel_bind_tokens
            SET used_at = now()
            WHERE user_id = $1 AND channel_type = $2 AND used_at IS NULL
            "#,
        )
        .bind(user_id.0)
        .bind(channel_type.as_str())
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("revoke old bind tokens failed".into()))?;

        sqlx::query(
            "DELETE FROM channel_bind_tokens WHERE expires_at < now() - interval '1 day'",
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("prune expired bind tokens failed".into()))?;

        sqlx::query(
            r#"
            INSERT INTO channel_bind_tokens (id, user_id, channel_type, token_hash, expires_at)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(user_id.0)
        .bind(channel_type.as_str())
        .bind(token_hash)
        .bind(expires_at)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("insert channel bind token failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("bind token tx commit failed".into()))?;
        Ok(())
    }

    async fn consume_bind_token_and_connect(
        &self,
        channel_type: ChannelType,
        token_hash: &str,
        external_chat_id: &str,
    ) -> Result<Option<UserId>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("tx begin failed".into()))?;

        let user_id: Option<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE channel_bind_tokens
            SET used_at = now()
            WHERE token_hash = $1
              AND channel_type = $2
              AND used_at IS NULL
              AND expires_at > now()
            RETURNING user_id
            "#,
        )
        .bind(token_hash)
        .bind(channel_type.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("consume bind token failed".into()))?;

        let Some(uid) = user_id else {
            tx.commit()
                .await
                .map_err(|_| DomainError::Internal("tx commit failed".into()))?;
            return Ok(None);
        };

        sqlx::query(
            r#"
            INSERT INTO notification_channels (
                id, user_id, channel_type, external_chat_id, is_enabled, verified_at, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, TRUE, now(), now(), now())
            ON CONFLICT (user_id, channel_type) DO UPDATE
            SET external_chat_id = EXCLUDED.external_chat_id,
                is_enabled = TRUE,
                verified_at = now(),
                updated_at = now()
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(uid)
        .bind(channel_type.as_str())
        .bind(external_chat_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("upsert bot channel failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("tx commit failed".into()))?;

        Ok(Some(UserId(uid)))
    }

    async fn toggle_channel(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
        enabled: bool,
        email_verified: bool,
    ) -> Result<NotificationChannelState, DomainError> {
        if channel_type == ChannelType::Email {
            if enabled && !email_verified {
                return Err(DomainError::Validation(
                    "Сначала подтвердите электронную почту через одноразовый код в профиле".into(),
                ));
            }
            let verified_at = if email_verified { Some(Utc::now()) } else { None };
            let row = sqlx::query(
                r#"
                INSERT INTO notification_channels (
                    id, user_id, channel_type, is_enabled, verified_at, created_at, updated_at
                )
                VALUES ($1, $2, 'email', $3, $4, now(), now())
                ON CONFLICT (user_id, channel_type) DO UPDATE
                SET is_enabled = EXCLUDED.is_enabled,
                    verified_at = COALESCE(notification_channels.verified_at, EXCLUDED.verified_at),
                    updated_at = now()
                RETURNING is_enabled, verified_at, updated_at
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(user_id.0)
            .bind(enabled)
            .bind(verified_at)
            .fetch_one(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("toggle email channel failed".into()))?;

            return Ok(NotificationChannelState {
                channel_type: ChannelType::Email,
                is_connected: email_verified,
                is_enabled: row.get::<bool, _>("is_enabled") && email_verified,
                verified_at: row.get("verified_at"),
                updated_at: Some(row.get("updated_at")),
            });
        }

        let existing = sqlx::query(
            r#"
            SELECT verified_at, external_chat_id, push_endpoint
            FROM notification_channels
            WHERE user_id = $1 AND channel_type = $2
            "#,
        )
        .bind(user_id.0)
        .bind(channel_type.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("read channel failed".into()))?;

        let is_connected = existing.as_ref().is_some_and(|r| {
            let v: Option<DateTime<Utc>> = r.get("verified_at");
            let c: Option<String> = r.get("external_chat_id");
            let p: Option<String> = r.get("push_endpoint");
            v.is_some() && (c.is_some() || p.is_some())
        });

        if enabled && !is_connected {
            return Err(DomainError::Validation(
                "Сначала подключите этот канал по кнопке подключения".into(),
            ));
        }

        if existing.is_none() {
            return Ok(NotificationChannelState {
                channel_type,
                is_connected: false,
                is_enabled: false,
                verified_at: None,
                updated_at: None,
            });
        }

        let row = sqlx::query(
            r#"
            UPDATE notification_channels
            SET is_enabled = $3,
                updated_at = now()
            WHERE user_id = $1 AND channel_type = $2
            RETURNING is_enabled, verified_at, updated_at
            "#,
        )
        .bind(user_id.0)
        .bind(channel_type.as_str())
        .bind(enabled)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("update channel failed".into()))?;

        Ok(NotificationChannelState {
            channel_type,
            is_connected,
            is_enabled: row.get("is_enabled"),
            verified_at: row.get("verified_at"),
            updated_at: Some(row.get("updated_at")),
        })
    }

    async fn upsert_web_push(
        &self,
        user_id: UserId,
        input: &WebPushSubscriptionInput,
    ) -> Result<NotificationChannelState, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO notification_channels (
                id, user_id, channel_type, push_endpoint, push_p256dh, push_auth,
                is_enabled, verified_at, created_at, updated_at
            )
            VALUES ($1, $2, 'web_push', $3, $4, $5, TRUE, now(), now(), now())
            ON CONFLICT (user_id, channel_type) DO UPDATE
            SET push_endpoint = EXCLUDED.push_endpoint,
                push_p256dh = EXCLUDED.push_p256dh,
                push_auth = EXCLUDED.push_auth,
                is_enabled = TRUE,
                verified_at = now(),
                updated_at = now()
            RETURNING is_enabled, verified_at, updated_at
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(user_id.0)
        .bind(input.endpoint.trim())
        .bind(input.p256dh.trim())
        .bind(input.auth.trim())
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("upsert web push failed".into()))?;

        Ok(NotificationChannelState {
            channel_type: ChannelType::WebPush,
            is_connected: true,
            is_enabled: row.get("is_enabled"),
            verified_at: row.get("verified_at"),
            updated_at: Some(row.get("updated_at")),
        })
    }

    async fn create_announcement_and_enqueue(
        &self,
        master_id: MasterId,
        title: &str,
        body: &str,
        target_qr_id: Option<Uuid>,
        idempotency_key: Option<&str>,
    ) -> Result<CreatedAnnouncementBatch, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("tx begin failed".into()))?;

        // Атомарная сериализация публикаций одного мастера для защиты от гонки антиспам-лимита.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(format!("announcement_master:{}", master_id.0))
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("advisory lock failed".into()))?;

        // Проверка идемпотентности до проверки лимита.
        if let Some(key) = idempotency_key {
            let existing = sqlx::query(
                r#"
                SELECT id, master_id, title, body, target_qr_id, target_qr_label,
                       recipients_count, delivered_count, created_at
                FROM announcements
                WHERE master_id = $1 AND idempotency_key = $2
                "#,
            )
            .bind(master_id.0)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("idempotency lookup failed".into()))?;

            if let Some(row) = existing {
                tx.commit()
                    .await
                    .map_err(|_| DomainError::Internal("tx commit failed".into()))?;
                return Ok(CreatedAnnouncementBatch {
                    announcement: row_to_announcement(&row),
                    recipient_user_ids: Vec::new(),
                    deduplicated: true,
                });
            }
        }

        // Проверка блокировки витрины или рассылок мастера оператором платформы.
        let blocked: Option<bool> = sqlx::query_scalar(
            "SELECT (is_blocked OR is_broadcasts_blocked) FROM masters WHERE id = $1",
        )
        .bind(master_id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("master status lookup failed".into()))?;
        match blocked {
            None => {
                return Err(DomainError::Forbidden(
                    "Профиль мастера не найден".into(),
                ));
            }
            Some(true) => {
                return Err(DomainError::Forbidden(
                    "Отправка анонсов ограничена модератором платформы".into(),
                ));
            }
            Some(false) => {}
        }

        // Антиспам-лимит: не более 2 анонсов за скользящие 7 дней.
        let quota = self.compute_quota_tx(&mut tx, master_id).await?;
        if quota.used_this_week >= quota.weekly_limit {
            return Err(DomainError::RateLimited);
        }

        // Изоляция QR-метки по master_id (без existence oracle).
        let target_qr_label: Option<String> = if let Some(qr_id) = target_qr_id {
            let label: Option<String> = sqlx::query_scalar(
                "SELECT label FROM qr_codes WHERE id = $1 AND master_id = $2",
            )
            .bind(qr_id)
            .bind(master_id.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("qr ownership lookup failed".into()))?;
            match label {
                Some(l) => Some(l),
                None => {
                    return Err(DomainError::Forbidden(
                        "Указанный QR-код недоступен для вашей витрины".into(),
                    ));
                }
            }
        } else {
            None
        };

        // Выборка получателей: только клиенты этого мастера, давшие согласие на анонсы
        // (последняя запись marketing_announcements = granted) и не отписавшиеся от мастера.
        let recipient_rows = sqlx::query(
            r#"
            SELECT mc.id AS client_id, mc.user_id AS user_id
            FROM master_clients mc
            JOIN users u ON u.id = mc.user_id AND u.is_blocked = FALSE
            WHERE mc.master_id = $1
              AND mc.user_id IS NOT NULL
              AND ($2::uuid IS NULL OR mc.source_qr_id = $2)
              AND NOT EXISTS (
                  SELECT 1 FROM client_unsubscribes cu
                  WHERE cu.master_id = mc.master_id AND cu.user_id = mc.user_id
              )
              AND COALESCE((
                  SELECT cal.granted
                  FROM consent_audit_log cal
                  WHERE cal.user_id = mc.user_id
                    AND cal.consent_type = 'marketing_announcements'
                  ORDER BY cal.created_at DESC, cal.id DESC
                  LIMIT 1
              ), FALSE) = TRUE
            ORDER BY mc.created_at ASC
            "#,
        )
        .bind(master_id.0)
        .bind(target_qr_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("select announcement recipients failed".into()))?;

        let recipients_count = i32::try_from(recipient_rows.len()).unwrap_or(i32::MAX);
        let announcement_id = Uuid::now_v7();

        let ann_row = sqlx::query(
            r#"
            INSERT INTO announcements (
                id, master_id, title, body, target_qr_id, target_qr_label,
                recipients_count, delivered_count, idempotency_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 0, $8)
            RETURNING id, master_id, title, body, target_qr_id, target_qr_label,
                      recipients_count, delivered_count, created_at
            "#,
        )
        .bind(announcement_id)
        .bind(master_id.0)
        .bind(title)
        .bind(body)
        .bind(target_qr_id)
        .bind(&target_qr_label)
        .bind(recipients_count)
        .bind(idempotency_key)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("insert announcement failed".into()))?;

        let mut recipient_user_ids = Vec::with_capacity(recipient_rows.len());

        // Для каждого получателя определяем активные каналы и создаём outbox-задачи в jobs.
        for rec in &recipient_rows {
            let client_id: Uuid = rec.get("client_id");
            let user_id: Uuid = rec.get("user_id");
            recipient_user_ids.push(UserId(user_id));

            let channels: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT channel_type
                FROM notification_channels
                WHERE user_id = $1
                  AND is_enabled = TRUE
                  AND verified_at IS NOT NULL
                "#,
            )
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("load recipient channels failed".into()))?;

            if channels.is_empty() {
                // Если внешние каналы не подключены — фиксируем доставку в ленту кабинета (in_app).
                sqlx::query(
                    r#"
                    INSERT INTO announcement_deliveries (
                        id, announcement_id, master_id, client_id, user_id, channel_type, status, delivered_at
                    )
                    VALUES ($1, $2, $3, $4, $5, 'in_app', 'sent', now())
                    ON CONFLICT (announcement_id, client_id, channel_type) DO NOTHING
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(announcement_id)
                .bind(master_id.0)
                .bind(client_id)
                .bind(user_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("insert in_app delivery failed".into()))?;
            } else {
                for ch in channels {
                    let delivery_id = Uuid::now_v7();
                    sqlx::query(
                        r#"
                        INSERT INTO announcement_deliveries (
                            id, announcement_id, master_id, client_id, user_id, channel_type, status
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, 'queued')
                        ON CONFLICT (announcement_id, client_id, channel_type) DO NOTHING
                        "#,
                    )
                    .bind(delivery_id)
                    .bind(announcement_id)
                    .bind(master_id.0)
                    .bind(client_id)
                    .bind(user_id)
                    .bind(&ch)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| DomainError::Internal("insert queued delivery failed".into()))?;

                    let dedup_key = format!("deliver_announcement:{announcement_id}:{client_id}:{ch}");
                    let payload = json!({
                        "delivery_id": delivery_id,
                        "announcement_id": announcement_id,
                        "master_id": master_id.0,
                        "user_id": user_id,
                        "channel_type": ch
                    });

                    sqlx::query(
                        r#"
                        INSERT INTO jobs (id, job_type, status, run_at, max_attempts, dedup_key, payload)
                        VALUES ($1, 'deliver_announcement', 'pending', now(), 5, $2, $3)
                        ON CONFLICT (dedup_key) DO NOTHING
                        "#,
                    )
                    .bind(Uuid::now_v7())
                    .bind(&dedup_key)
                    .bind(payload)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| DomainError::Internal("enqueue delivery job failed".into()))?;
                }
            }
        }

        // Актуализируем delivered_count для мгновенно доставленных in_app получателей.
        let delivered_now: i32 = sqlx::query_scalar(
            r#"
            UPDATE announcements a
            SET delivered_count = (
                SELECT COUNT(DISTINCT d.client_id)::int
                FROM announcement_deliveries d
                WHERE d.announcement_id = a.id AND d.status = 'sent'
            )
            WHERE a.id = $1
            RETURNING delivered_count
            "#,
        )
        .bind(announcement_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("update initial delivered_count failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("tx commit failed".into()))?;

        let mut announcement = row_to_announcement(&ann_row);
        announcement.delivered_count = delivered_now;

        Ok(CreatedAnnouncementBatch {
            announcement,
            recipient_user_ids,
            deduplicated: false,
        })
    }

    async fn list_master_announcements(
        &self,
        master_id: MasterId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<AnnouncementPage, DomainError> {
        let fetch_limit = limit + 1;
        let rows = if let Some(cur) = cursor {
            sqlx::query(
                r#"
                SELECT id, master_id, title, body, target_qr_id, target_qr_label,
                       recipients_count, delivered_count, created_at
                FROM announcements
                WHERE master_id = $1
                  AND (created_at, id) < ($2, $3)
                ORDER BY created_at DESC, id DESC
                LIMIT $4
                "#,
            )
            .bind(master_id.0)
            .bind(cur.created_at)
            .bind(cur.id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list master announcements failed".into()))?
        } else {
            sqlx::query(
                r#"
                SELECT id, master_id, title, body, target_qr_id, target_qr_label,
                       recipients_count, delivered_count, created_at
                FROM announcements
                WHERE master_id = $1
                ORDER BY created_at DESC, id DESC
                LIMIT $2
                "#,
            )
            .bind(master_id.0)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list master announcements failed".into()))?
        };

        let mut items: Vec<Announcement> = rows.iter().map(row_to_announcement).collect();
        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|a| AnnouncementCursor {
                created_at: a.created_at,
                id: a.id,
            })
        } else {
            None
        };

        let quota = self.compute_quota_pool(master_id).await?;
        Ok(AnnouncementPage {
            items,
            next_cursor,
            quota,
        })
    }

    async fn list_client_announcements(
        &self,
        user_id: UserId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<ClientAnnouncementPage, DomainError> {
        let fetch_limit = limit + 1;
        let rows = if let Some(cur) = cursor {
            sqlx::query(
                r#"
                SELECT a.id, a.master_id, m.slug AS master_slug, m.display_name AS master_name,
                       a.title, a.body, a.created_at
                FROM announcements a
                JOIN masters m ON m.id = a.master_id AND m.is_blocked = FALSE
                JOIN master_clients mc ON mc.master_id = a.master_id AND mc.user_id = $1
                WHERE (a.target_qr_id IS NULL OR mc.source_qr_id = a.target_qr_id)
                  AND NOT EXISTS (
                      SELECT 1 FROM client_unsubscribes cu
                      WHERE cu.master_id = a.master_id AND cu.user_id = $1
                  )
                  AND COALESCE((
                      SELECT cal.granted
                      FROM consent_audit_log cal
                      WHERE cal.user_id = $1
                        AND cal.consent_type = 'marketing_announcements'
                      ORDER BY cal.created_at DESC, cal.id DESC
                      LIMIT 1
                  ), FALSE) = TRUE
                  AND (a.created_at, a.id) < ($2, $3)
                ORDER BY a.created_at DESC, a.id DESC
                LIMIT $4
                "#,
            )
            .bind(user_id.0)
            .bind(cur.created_at)
            .bind(cur.id)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list client announcements failed".into()))?
        } else {
            sqlx::query(
                r#"
                SELECT a.id, a.master_id, m.slug AS master_slug, m.display_name AS master_name,
                       a.title, a.body, a.created_at
                FROM announcements a
                JOIN masters m ON m.id = a.master_id AND m.is_blocked = FALSE
                JOIN master_clients mc ON mc.master_id = a.master_id AND mc.user_id = $1
                WHERE (a.target_qr_id IS NULL OR mc.source_qr_id = a.target_qr_id)
                  AND NOT EXISTS (
                      SELECT 1 FROM client_unsubscribes cu
                      WHERE cu.master_id = a.master_id AND cu.user_id = $1
                  )
                  AND COALESCE((
                      SELECT cal.granted
                      FROM consent_audit_log cal
                      WHERE cal.user_id = $1
                        AND cal.consent_type = 'marketing_announcements'
                      ORDER BY cal.created_at DESC, cal.id DESC
                      LIMIT 1
                  ), FALSE) = TRUE
                ORDER BY a.created_at DESC, a.id DESC
                LIMIT $2
                "#,
            )
            .bind(user_id.0)
            .bind(fetch_limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("list client announcements failed".into()))?
        };

        let mut items: Vec<ClientAnnouncementItem> = rows
            .into_iter()
            .map(|r| ClientAnnouncementItem {
                id: r.get("id"),
                master_id: MasterId(r.get("master_id")),
                master_slug: r.get("master_slug"),
                master_name: r.get("master_name"),
                title: r.get("title"),
                body: r.get("body"),
                created_at: r.get("created_at"),
            })
            .collect();

        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|a| AnnouncementCursor {
                created_at: a.created_at,
                id: a.id,
            })
        } else {
            None
        };

        Ok(ClientAnnouncementPage { items, next_cursor })
    }

    async fn set_master_unsubscribe(
        &self,
        user_id: UserId,
        master_id: MasterId,
        unsubscribed: bool,
    ) -> Result<(), DomainError> {
        let master_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM masters WHERE id = $1)")
                .bind(master_id.0)
                .fetch_one(&self.pool)
                .await
                .map_err(|_| DomainError::Internal("check master exists failed".into()))?;
        if !master_exists {
            return Err(DomainError::NotFound("Мастер не найден".into()));
        }

        if unsubscribed {
            sqlx::query(
                r#"
                INSERT INTO client_unsubscribes (id, master_id, user_id)
                VALUES ($1, $2, $3)
                ON CONFLICT (master_id, user_id) DO NOTHING
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(master_id.0)
            .bind(user_id.0)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("insert unsubscribe failed".into()))?;
        } else {
            sqlx::query(
                "DELETE FROM client_unsubscribes WHERE master_id = $1 AND user_id = $2",
            )
            .bind(master_id.0)
            .bind(user_id.0)
            .execute(&self.pool)
            .await
            .map_err(|_| DomainError::Internal("delete unsubscribe failed".into()))?;
        }
        Ok(())
    }

    async fn reclaim_stale_jobs(&self) -> Result<u64, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("reclaim stale tx begin failed".into()))?;

        let rows = sqlx::query(
            r#"
            UPDATE jobs
            SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'pending' END,
                run_at = now(),
                last_error_code = COALESCE(last_error_code, 'WORKER_TIMEOUT'),
                updated_at = now()
            WHERE status = 'processing'
              AND updated_at < now() - interval '5 minutes'
            RETURNING status, payload
            "#,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("reclaim stale jobs failed".into()))?;

        let count = rows.len() as u64;
        for row in rows {
            let status: String = row.get("status");
            if status == "failed" {
                let payload: serde_json::Value = row.get("payload");
                if let Some(delivery_id) = payload
                    .get("delivery_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                {
                    sqlx::query(
                        "UPDATE announcement_deliveries SET status = 'failed', error_code = 'WORKER_TIMEOUT' WHERE id = $1 AND status = 'queued'",
                    )
                    .bind(delivery_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| DomainError::Internal("mark timed out delivery failed".into()))?;
                }
            }
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("reclaim stale tx commit failed".into()))?;
        Ok(count)
    }

    async fn claim_delivery_jobs(&self, limit: i64) -> Result<Vec<ClaimedDeliveryJob>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("claim jobs tx begin failed".into()))?;

        let claimed_rows = sqlx::query(
            r#"
            WITH next_jobs AS (
                SELECT id
                FROM jobs
                WHERE status = 'pending'
                  AND job_type = 'deliver_announcement'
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
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("claim delivery jobs failed".into()))?;

        let mut results = Vec::with_capacity(claimed_rows.len());
        for row in claimed_rows {
            let job_id: Uuid = row.get("id");
            let attempts: i32 = row.get("attempts");
            let max_attempts: i32 = row.get("max_attempts");
            let payload: serde_json::Value = row.get("payload");

            let delivery_id = payload
                .get("delivery_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            let Some(delivery_id) = delivery_id else {
                sqlx::query(
                    "UPDATE jobs SET status = 'failed', last_error_code = 'INVALID_PAYLOAD', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark invalid job failed".into()))?;
                continue;
            };

            let detail = sqlx::query(
                r#"
                SELECT d.id AS delivery_id,
                       d.announcement_id,
                       d.master_id,
                       d.user_id,
                       d.channel_type,
                       a.title,
                       a.body,
                       m.display_name AS master_name,
                       (m.is_blocked OR m.is_broadcasts_blocked) AS master_blocked,
                       u.email AS destination_email,
                       u.email_verified_at IS NOT NULL AS email_verified,
                       u.is_blocked AS user_blocked,
                       nc.id IS NOT NULL AS channel_active,
                       nc.external_chat_id,
                       nc.push_endpoint,
                       nc.push_p256dh,
                       nc.push_auth,
                       EXISTS (
                           SELECT 1 FROM client_unsubscribes cu
                           WHERE cu.master_id = d.master_id AND cu.user_id = d.user_id
                       ) AS is_unsubscribed,
                       COALESCE((
                           SELECT cal.granted
                           FROM consent_audit_log cal
                           WHERE cal.user_id = d.user_id
                             AND cal.consent_type = 'marketing_announcements'
                           ORDER BY cal.created_at DESC, cal.id DESC
                           LIMIT 1
                       ), FALSE) AS has_marketing_consent
                FROM announcement_deliveries d
                JOIN announcements a ON a.id = d.announcement_id
                JOIN masters m ON m.id = d.master_id
                JOIN users u ON u.id = d.user_id
                LEFT JOIN notification_channels nc
                  ON nc.user_id = d.user_id
                 AND nc.channel_type = d.channel_type
                 AND nc.is_enabled = TRUE
                 AND nc.verified_at IS NOT NULL
                WHERE d.id = $1
                "#,
            )
            .bind(delivery_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("load delivery details failed".into()))?;

            let Some(det) = detail else {
                sqlx::query(
                    "UPDATE jobs SET status = 'done', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark orphan job done failed".into()))?;
                continue;
            };

            let is_unsubscribed: bool = det.get("is_unsubscribed");
            let has_marketing_consent: bool = det.get("has_marketing_consent");
            let user_blocked: bool = det.get("user_blocked");
            let master_blocked: bool = det.get("master_blocked");
            if master_blocked {
                sqlx::query(
                    "UPDATE announcement_deliveries SET status = 'failed', error_code = 'MASTER_BLOCKED' WHERE id = $1",
                )
                .bind(delivery_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark master blocked delivery failed".into()))?;
                sqlx::query(
                    "UPDATE jobs SET status = 'done', last_error_code = 'MASTER_BLOCKED', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark master blocked job done failed".into()))?;
                continue;
            }
            if is_unsubscribed || !has_marketing_consent || user_blocked {
                sqlx::query(
                    "UPDATE announcement_deliveries SET status = 'skipped_unsubscribed' WHERE id = $1",
                )
                .bind(delivery_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark skipped delivery failed".into()))?;
                sqlx::query("UPDATE jobs SET status = 'done', updated_at = now() WHERE id = $1")
                    .bind(job_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| DomainError::Internal("mark unsubscribed job done failed".into()))?;
                continue;
            }

            let raw_ch: String = det.get("channel_type");
            let Ok(channel_type) = ChannelType::parse(&raw_ch) else {
                sqlx::query(
                    "UPDATE announcement_deliveries SET status = 'failed', error_code = 'UNKNOWN_CHANNEL' WHERE id = $1",
                )
                .bind(delivery_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark unknown channel delivery failed".into()))?;
                sqlx::query(
                    "UPDATE jobs SET status = 'failed', last_error_code = 'UNKNOWN_CHANNEL', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark unknown channel job failed".into()))?;
                continue;
            };

            let channel_active: bool = det.get("channel_active");
            let email_verified: bool = det.get("email_verified");
            if !channel_active || (channel_type == ChannelType::Email && !email_verified) {
                sqlx::query(
                    "UPDATE announcement_deliveries SET status = 'failed', error_code = 'CHANNEL_DISABLED' WHERE id = $1",
                )
                .bind(delivery_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark disabled channel delivery failed".into()))?;
                sqlx::query(
                    "UPDATE jobs SET status = 'done', last_error_code = 'CHANNEL_DISABLED', updated_at = now() WHERE id = $1",
                )
                .bind(job_id)
                .execute(&mut *tx)
                .await
                .map_err(|_| DomainError::Internal("mark disabled channel job done failed".into()))?;
                continue;
            }

            results.push(ClaimedDeliveryJob {
                job_id,
                attempts,
                max_attempts,
                delivery_id,
                announcement_id: det.get("announcement_id"),
                master_id: MasterId(det.get("master_id")),
                master_name: det.get("master_name"),
                user_id: UserId(det.get("user_id")),
                channel_type,
                title: det.get("title"),
                body: det.get("body"),
                destination_email: det.get("destination_email"),
                external_chat_id: det.get("external_chat_id"),
                push_endpoint: det.get("push_endpoint"),
                push_p256dh: det.get("push_p256dh"),
                push_auth: det.get("push_auth"),
            });
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("claim jobs tx commit failed".into()))?;

        Ok(results)
    }

    async fn mark_delivery_job_succeeded(
        &self,
        job_id: Uuid,
        delivery_id: Uuid,
        announcement_id: Uuid,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark job succeeded tx begin failed".into()))?;

        sqlx::query(
            "UPDATE jobs SET status = 'done', last_error_code = NULL, updated_at = now() WHERE id = $1",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("mark job done failed".into()))?;

        sqlx::query(
            "UPDATE announcement_deliveries SET status = 'sent', error_code = NULL, delivered_at = now() WHERE id = $1",
        )
        .bind(delivery_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("mark delivery sent failed".into()))?;

        sqlx::query(
            r#"
            UPDATE announcements a
            SET delivered_count = (
                SELECT COUNT(DISTINCT d.client_id)::int
                FROM announcement_deliveries d
                WHERE d.announcement_id = a.id AND d.status = 'sent'
            )
            WHERE a.id = $1
            "#,
        )
        .bind(announcement_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| DomainError::Internal("recompute delivered_count failed".into()))?;

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("mark job succeeded tx commit failed".into()))?;
        Ok(())
    }

    async fn mark_delivery_job_failed(
        &self,
        job_id: Uuid,
        delivery_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| DomainError::Internal("mark job failed tx begin failed".into()))?;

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
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("reschedule delivery job failed".into()))?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = 'failed', last_error_code = $2, updated_at = now() WHERE id = $1",
            )
            .bind(job_id)
            .bind(error_code)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark job permanently failed".into()))?;

            sqlx::query(
                "UPDATE announcement_deliveries SET status = 'failed', error_code = $2 WHERE id = $1",
            )
            .bind(delivery_id)
            .bind(error_code)
            .execute(&mut *tx)
            .await
            .map_err(|_| DomainError::Internal("mark delivery failed".into()))?;
        }

        tx.commit()
            .await
            .map_err(|_| DomainError::Internal("mark job failed tx commit failed".into()))?;

        Ok(will_retry)
    }
}

fn row_to_announcement(row: &sqlx::postgres::PgRow) -> Announcement {
    Announcement {
        id: row.get("id"),
        master_id: MasterId(row.get("master_id")),
        title: row.get("title"),
        body: row.get("body"),
        target_qr_id: row.get("target_qr_id"),
        target_qr_label: row.get("target_qr_label"),
        recipients_count: row.get("recipients_count"),
        delivered_count: row.get("delivered_count"),
        created_at: row.get("created_at"),
    }
}
