use crate::{DomainError, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Типизированный без-ПДн конверт событий SSE (152-ФЗ: только идентификаторы и коды статусов).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RealtimePayload {
    OrderUpdated {
        order_id: Uuid,
        master_id: Uuid,
        status: String,
    },
    BonusUpdated {
        master_id: Uuid,
        client_id: Uuid,
        balance_points: i32,
    },
    AnnouncementPublished {
        master_id: Uuid,
        announcement_id: Uuid,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealtimeEvent {
    pub id: i64,
    pub recipient_user_id: UserId,
    pub event_type: String,
    pub payload: RealtimePayload,
    pub occurred_at: DateTime<Utc>,
}

#[async_trait]
pub trait EventPublisherPort: Send + Sync {
    async fn publish(
        &self,
        recipient_user_id: UserId,
        event_type: &str,
        payload: RealtimePayload,
    ) -> Result<RealtimeEvent, DomainError>;
}
