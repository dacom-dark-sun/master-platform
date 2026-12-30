use crate::{DomainError, MasterId, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Недельный антиспам-лимит анонсов от одного мастера (FR46).
pub const WEEKLY_ANNOUNCEMENT_LIMIT: i32 = 2;

/// Максимальный срок действия одноразового токена привязки бота (15 минут).
pub const BIND_TOKEN_TTL_MINUTES: i64 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelType {
    Email,
    Telegram,
    Vk,
    Max,
    WebPush,
}

impl ChannelType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Telegram => "telegram",
            Self::Vk => "vk",
            Self::Max => "max",
            Self::WebPush => "web_push",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "email" => Ok(Self::Email),
            "telegram" => Ok(Self::Telegram),
            "vk" => Ok(Self::Vk),
            "max" => Ok(Self::Max),
            "web_push" => Ok(Self::WebPush),
            _ => Err(DomainError::Validation(
                "Неизвестный канал уведомлений".into(),
            )),
        }
    }

    pub fn is_bot_channel(&self) -> bool {
        matches!(self, Self::Telegram | Self::Vk | Self::Max)
    }

    pub fn all() -> [Self; 5] {
        [
            Self::Email,
            Self::Telegram,
            Self::Vk,
            Self::Max,
            Self::WebPush,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationChannelState {
    pub channel_type: ChannelType,
    pub is_connected: bool,
    pub is_enabled: bool,
    pub verified_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindChannelStart {
    pub channel_type: ChannelType,
    pub deep_link: String,
    pub bot_handle: String,
    pub expires_at: DateTime<Utc>,
    pub sandbox_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WebPushSubscriptionInput {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

impl WebPushSubscriptionInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        let endpoint = self.endpoint.trim();
        let Some(rest) = endpoint.strip_prefix("https://") else {
            return Err(DomainError::Validation(
                "Адрес Web Push подписки должен начинаться с https://".into(),
            ));
        };
        if endpoint.len() > 1024 {
            return Err(DomainError::Validation(
                "Адрес Web Push подписки слишком длинный".into(),
            ));
        }
        let host = rest
            .split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let allowed_suffixes = [
            "fcm.googleapis.com",
            "updates.push.services.mozilla.com",
            "push.services.mozilla.com",
            "notify.windows.com",
            "push.apple.com",
            "wpush.yandex.ru",
            "push.vk.com",
        ];
        let host_allowed = allowed_suffixes
            .iter()
            .any(|s| host == *s || host.ends_with(&format!(".{s}")));
        if !host_allowed {
            return Err(DomainError::Validation(
                "Неподдерживаемый домен Web Push сервиса".into(),
            ));
        }
        if self.p256dh.trim().len() < 16 || self.p256dh.len() > 512 {
            return Err(DomainError::Validation(
                "Некорректный ключ шифрования p256dh".into(),
            ));
        }
        if self.auth.trim().len() < 8 || self.auth.len() > 256 {
            return Err(DomainError::Validation(
                "Некорректный ключ авторизации Web Push".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnouncementQuota {
    pub used_this_week: i32,
    pub weekly_limit: i32,
    pub remaining_this_week: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Announcement {
    pub id: Uuid,
    pub master_id: MasterId,
    pub title: String,
    pub body: String,
    pub target_qr_id: Option<Uuid>,
    pub target_qr_label: Option<String>,
    pub recipients_count: i32,
    pub delivered_count: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientAnnouncementItem {
    pub id: Uuid,
    pub master_id: MasterId,
    pub master_slug: String,
    pub master_name: String,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct AnnouncementCursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct AnnouncementPage {
    pub items: Vec<Announcement>,
    pub next_cursor: Option<AnnouncementCursor>,
    pub quota: AnnouncementQuota,
}

#[derive(Debug, Clone)]
pub struct ClientAnnouncementPage {
    pub items: Vec<ClientAnnouncementItem>,
    pub next_cursor: Option<AnnouncementCursor>,
}

#[derive(Debug, Clone)]
pub struct CreateAnnouncementInput {
    pub title: String,
    pub body: String,
    pub target_qr_id: Option<Uuid>,
    pub idempotency_key: Option<String>,
}

impl CreateAnnouncementInput {
    pub fn validate(&self) -> Result<(String, String, Option<String>), DomainError> {
        let title = self.title.trim();
        let body = self.body.trim();
        if title.chars().count() < 3 || title.chars().count() > 120 {
            return Err(DomainError::Validation(
                "Заголовок анонса должен содержать от 3 до 120 символов".into(),
            ));
        }
        if body.chars().count() < 5 || body.chars().count() > 2000 {
            return Err(DomainError::Validation(
                "Текст анонса должен содержать от 5 до 2000 символов".into(),
            ));
        }
        let normalized_key = match &self.idempotency_key {
            Some(key) => {
                let trimmed = key.trim();
                if trimmed.is_empty() || trimmed.len() > 128 {
                    return Err(DomainError::Validation(
                        "Некорректный ключ идемпотентности".into(),
                    ));
                }
                Some(trimmed.to_string())
            }
            None => None,
        };
        Ok((title.to_string(), body.to_string(), normalized_key))
    }
}

#[derive(Debug, Clone)]
pub struct CreatedAnnouncementBatch {
    pub announcement: Announcement,
    pub recipient_user_ids: Vec<UserId>,
    pub deduplicated: bool,
}

#[derive(Debug, Clone)]
pub struct ClaimedDeliveryJob {
    pub job_id: Uuid,
    pub attempts: i32,
    pub max_attempts: i32,
    pub delivery_id: Uuid,
    pub announcement_id: Uuid,
    pub master_id: MasterId,
    pub master_name: String,
    pub user_id: UserId,
    pub channel_type: ChannelType,
    pub title: String,
    pub body: String,
    pub destination_email: Option<String>,
    pub external_chat_id: Option<String>,
    pub push_endpoint: Option<String>,
    pub push_p256dh: Option<String>,
    pub push_auth: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct JobTickSummary {
    pub claimed: usize,
    pub succeeded: usize,
    pub retried: usize,
    pub failed: usize,
}

#[async_trait]
pub trait MessagingRepoPort: Send + Sync {
    async fn list_channels(&self, user_id: UserId) -> Result<Vec<NotificationChannelState>, DomainError>;

    async fn create_bind_token(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn consume_bind_token_and_connect(
        &self,
        channel_type: ChannelType,
        token_hash: &str,
        external_chat_id: &str,
    ) -> Result<Option<UserId>, DomainError>;

    async fn toggle_channel(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
        enabled: bool,
        email_verified: bool,
    ) -> Result<NotificationChannelState, DomainError>;

    async fn upsert_web_push(
        &self,
        user_id: UserId,
        input: &WebPushSubscriptionInput,
    ) -> Result<NotificationChannelState, DomainError>;

    async fn create_announcement_and_enqueue(
        &self,
        master_id: MasterId,
        title: &str,
        body: &str,
        target_qr_id: Option<Uuid>,
        idempotency_key: Option<&str>,
    ) -> Result<CreatedAnnouncementBatch, DomainError>;

    async fn list_master_announcements(
        &self,
        master_id: MasterId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<AnnouncementPage, DomainError>;

    async fn list_client_announcements(
        &self,
        user_id: UserId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<ClientAnnouncementPage, DomainError>;

    async fn set_master_unsubscribe(
        &self,
        user_id: UserId,
        master_id: MasterId,
        unsubscribed: bool,
    ) -> Result<(), DomainError>;

    async fn reclaim_stale_jobs(&self) -> Result<u64, DomainError>;

    async fn claim_delivery_jobs(&self, limit: i64) -> Result<Vec<ClaimedDeliveryJob>, DomainError>;

    async fn mark_delivery_job_succeeded(
        &self,
        job_id: Uuid,
        delivery_id: Uuid,
        announcement_id: Uuid,
    ) -> Result<(), DomainError>;

    async fn mark_delivery_job_failed(
        &self,
        job_id: Uuid,
        delivery_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError>;
}

#[async_trait]
pub trait NotificationDispatcherPort: Send + Sync {
    async fn dispatch(
        &self,
        job: &ClaimedDeliveryJob,
        unsubscribe_url: &str,
    ) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_announcement_and_push_inputs() {
        let ok = CreateAnnouncementInput {
            title: "Весенний обжиг".into(),
            body: "В субботу в мастерской открываем свежую серию кружек.".into(),
            target_qr_id: None,
            idempotency_key: Some("ann-1".into()),
        };
        assert!(ok.validate().is_ok());

        let short_title = CreateAnnouncementInput {
            title: "Ок".into(),
            body: "Достаточно длинный текст анонса.".into(),
            target_qr_id: None,
            idempotency_key: None,
        };
        assert!(short_title.validate().is_err());

        let bad_push = WebPushSubscriptionInput {
            endpoint: "http://insecure.example/push".into(),
            p256dh: "1234567890123456".into(),
            auth: "12345678".into(),
        };
        assert!(bad_push.validate().is_err());
    }
}
