use async_trait::async_trait;
use chrono::{DateTime, Utc};
use master_platform_domain::realtime::{EventPublisherPort, RealtimeEvent, RealtimePayload};
use master_platform_domain::{DomainError, UserId};
use sqlx::{PgPool, Row};
use tokio::sync::broadcast;

/// Шина живых SSE-событий: персистентный буфер `realtime_events` (Last-Event-ID за 24 ч) + in-memory `tokio::sync::broadcast`.
pub struct PgRealtimeEventBus {
    pool: PgPool,
    tx: broadcast::Sender<RealtimeEvent>,
}

impl PgRealtimeEventBus {
    pub fn new(pool: PgPool) -> Self {
        let (tx, _) = broadcast::channel(512);
        Self { pool, tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RealtimeEvent> {
        self.tx.subscribe()
    }

    /// Досылка пропущенных событий конкретного пользователя по `Last-Event-ID` (строго за последние 24 часа).
    pub async fn replay_since(
        &self,
        recipient_user_id: UserId,
        last_event_id: i64,
        limit: i64,
    ) -> Result<Vec<RealtimeEvent>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, recipient_user_id, event_type, payload, created_at
            FROM realtime_events
            WHERE recipient_user_id = $1
              AND id > $2
              AND created_at >= NOW() - INTERVAL '24 hours'
            ORDER BY id ASC
            LIMIT $3
            "#,
        )
        .bind(recipient_user_id.0)
        .bind(last_event_id)
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("Ошибка чтения ленты событий".into()))?;

        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            let payload_val: serde_json::Value = row.get("payload");
            if let Ok(payload) = serde_json::from_value::<RealtimePayload>(payload_val) {
                events.push(RealtimeEvent {
                    id: row.get("id"),
                    recipient_user_id: UserId(row.get("recipient_user_id")),
                    event_type: row.get("event_type"),
                    payload,
                    occurred_at: row.get::<DateTime<Utc>, _>("created_at"),
                });
            }
        }
        Ok(events)
    }

    /// Удаляет события старше 24 часов (вызывается периодически, не держит лишних строк).
    pub async fn prune_older_than_24h(&self) {
        let _ = sqlx::query(
            "DELETE FROM realtime_events WHERE created_at < NOW() - INTERVAL '24 hours'",
        )
        .execute(&self.pool)
        .await;
    }
}

#[async_trait]
impl EventPublisherPort for PgRealtimeEventBus {
    async fn publish(
        &self,
        recipient_user_id: UserId,
        event_type: &str,
        payload: RealtimePayload,
    ) -> Result<RealtimeEvent, DomainError> {
        let payload_json = serde_json::to_value(&payload)
            .map_err(|_| DomainError::Internal("Ошибка сериализации события".into()))?;

        let row = sqlx::query(
            r#"
            INSERT INTO realtime_events (recipient_user_id, event_type, payload)
            VALUES ($1, $2, $3)
            RETURNING id, created_at
            "#,
        )
        .bind(recipient_user_id.0)
        .bind(event_type)
        .bind(payload_json)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| DomainError::Internal("Ошибка записи события SSE".into()))?;

        let event = RealtimeEvent {
            id: row.get("id"),
            recipient_user_id,
            event_type: event_type.to_string(),
            payload,
            occurred_at: row.get("created_at"),
        };

        // Игнорируем ошибку SendError, если сейчас нет активных SSE-подписчиков.
        let _ = self.tx.send(event.clone());
        Ok(event)
    }
}
