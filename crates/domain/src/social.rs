use crate::{DomainError, MasterId};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Максимальный горизонт планирования публикаций (14 дней).
pub const MAX_SCHEDULE_HORIZON_DAYS: i64 = 14;
/// Срок хранения файла во временном S3-буфере с запасом 24 ч поверх 14-дневного горизонта.
pub const SOCIAL_MEDIA_TTL_DAYS: i64 = MAX_SCHEDULE_HORIZON_DAYS + 1;
/// Лимит фото в соцсети (10 МБ).
pub const MAX_SOCIAL_IMAGE_BYTES: i64 = 10 * 1024 * 1024;
/// Лимит видео в соцсети (50 МБ — соответствует потолку Telegram Bot API без серверной перекодировки).
pub const MAX_SOCIAL_VIDEO_BYTES: i64 = 50 * 1024 * 1024;
/// Максимум медиафайлов на одну публикацию (карусель / альбом).
pub const MAX_SOCIAL_MEDIA_PER_POST: usize = 10;

/// Лёгкий разбор размеров (`tkhd`) и длительности (`mvhd`) MP4 без `ffprobe`.
/// Гарантирует, что Telegram не плющит вертикальные видео 1080x1920 в превью.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Mp4Meta {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_sec: Option<i32>,
}

pub fn parse_mp4_meta(head: &[u8]) -> Mp4Meta {
    let mut meta = Mp4Meta::default();

    // tkhd: ширина и высота в формате 16.16 с фиксированной точкой.
    if let Some(pos) = find_subslice(head, b"tkhd") {
        if pos + 5 < head.len() {
            let version = head[pos + 4];
            let base = if version == 1 { pos + 92 } else { pos + 80 };
            if base + 8 <= head.len() {
                let w = u32::from_be_bytes([
                    head[base],
                    head[base + 1],
                    head[base + 2],
                    head[base + 3],
                ]) >> 16;
                let h = u32::from_be_bytes([
                    head[base + 4],
                    head[base + 5],
                    head[base + 6],
                    head[base + 7],
                ]) >> 16;
                if w > 0 && h > 0 && w <= 8192 && h <= 8192 {
                    meta.width = Some(w as i32);
                    meta.height = Some(h as i32);
                }
            }
        }
    }

    // mvhd: timescale + duration.
    if let Some(pos) = find_subslice(head, b"mvhd") {
        if pos + 5 < head.len() {
            let version = head[pos + 4];
            let off = if version == 1 { pos + 24 } else { pos + 16 };
            if version == 1 && off + 12 <= head.len() {
                let timescale = u32::from_be_bytes([
                    head[off],
                    head[off + 1],
                    head[off + 2],
                    head[off + 3],
                ]) as u64;
                let duration = u64::from_be_bytes([
                    head[off + 4],
                    head[off + 5],
                    head[off + 6],
                    head[off + 7],
                    head[off + 8],
                    head[off + 9],
                    head[off + 10],
                    head[off + 11],
                ]);
                if timescale > 0 && duration > 0 {
                    meta.duration_sec = Some((duration / timescale).min(i32::MAX as u64) as i32);
                }
            } else if version == 0 && off + 8 <= head.len() {
                let timescale = u32::from_be_bytes([
                    head[off],
                    head[off + 1],
                    head[off + 2],
                    head[off + 3],
                ]);
                let duration = u32::from_be_bytes([
                    head[off + 4],
                    head[off + 5],
                    head[off + 6],
                    head[off + 7],
                ]);
                if timescale > 0 && duration > 0 {
                    meta.duration_sec = Some((duration / timescale).min(i32::MAX as u32) as i32);
                }
            }
        }
    }

    meta
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn validate_media_dimensions(
    width: Option<i32>,
    height: Option<i32>,
    duration_sec: Option<i32>,
) -> Result<(), DomainError> {
    if let Some(w) = width {
        if w <= 0 || w > 16384 {
            return Err(DomainError::Validation(
                "Ширина медиафайла должна быть от 1 до 16384 пикселей".into(),
            ));
        }
    }
    if let Some(h) = height {
        if h <= 0 || h > 16384 {
            return Err(DomainError::Validation(
                "Высота медиафайла должна быть от 1 до 16384 пикселей".into(),
            ));
        }
    }
    if let Some(d) = duration_sec {
        if !(0..=3600).contains(&d) {
            return Err(DomainError::Validation(
                "Длительность видео должна быть от 0 до 3600 секунд".into(),
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialPlatform {
    TelegramChannel,
    TelegramStories,
    VkGroup,
    Instagram,
}

impl SocialPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TelegramChannel => "telegram_channel",
            Self::TelegramStories => "telegram_stories",
            Self::VkGroup => "vk_group",
            Self::Instagram => "instagram",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "telegram_channel" => Ok(Self::TelegramChannel),
            "telegram_stories" => Ok(Self::TelegramStories),
            "vk_group" => Ok(Self::VkGroup),
            "instagram" => Ok(Self::Instagram),
            _ => Err(DomainError::Validation(
                "Неподдерживаемая площадка соцсети".into(),
            )),
        }
    }

    /// Максимальная длина текста/подписи для площадки (в символах).
    pub fn max_caption_chars(self, has_media: bool) -> usize {
        match self {
            Self::TelegramChannel => {
                if has_media {
                    1024
                } else {
                    4096
                }
            }
            Self::TelegramStories => 200,
            Self::VkGroup => 2048,
            Self::Instagram => 2200,
        }
    }

    /// Допустимые форматы публикаций для данной площадки.
    pub fn supports_kind(self, kind: SocialPostKind) -> bool {
        match self {
            Self::TelegramChannel => kind == SocialPostKind::Post,
            Self::TelegramStories => kind == SocialPostKind::Story,
            Self::VkGroup => kind == SocialPostKind::Post,
            Self::Instagram => matches!(
                kind,
                SocialPostKind::Post | SocialPostKind::Story | SocialPostKind::Reel
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialPostKind {
    Post,
    Story,
    Reel,
}

impl SocialPostKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::Story => "story",
            Self::Reel => "reel",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "post" => Ok(Self::Post),
            "story" => Ok(Self::Story),
            "reel" => Ok(Self::Reel),
            _ => Err(DomainError::Validation(
                "Некорректный формат публикации (ожидается post, story или reel)".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialMediaKind {
    Image,
    Video,
}

impl SocialMediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "image" => Ok(Self::Image),
            "video" => Ok(Self::Video),
            _ => Err(DomainError::Validation(
                "Некорректный тип медиа (ожидается image или video)".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialPostStatus {
    Draft,
    Scheduled,
    Publishing,
    Published,
    PartialFailed,
    Failed,
    Cancelled,
}

impl SocialPostStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scheduled => "scheduled",
            Self::Publishing => "publishing",
            Self::Published => "published",
            Self::PartialFailed => "partial_failed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "scheduled" => Ok(Self::Scheduled),
            "publishing" => Ok(Self::Publishing),
            "published" => Ok(Self::Published),
            "partial_failed" => Ok(Self::PartialFailed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::Validation("Неизвестный статус публикации".into())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialTargetStatus {
    Draft,
    Scheduled,
    Publishing,
    AwaitingContainer,
    Published,
    Failed,
    Cancelled,
}

impl SocialTargetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scheduled => "scheduled",
            Self::Publishing => "publishing",
            Self::AwaitingContainer => "awaiting_container",
            Self::Published => "published",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "draft" => Ok(Self::Draft),
            "scheduled" => Ok(Self::Scheduled),
            "publishing" => Ok(Self::Publishing),
            "awaiting_container" => Ok(Self::AwaitingContainer),
            "published" => Ok(Self::Published),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(DomainError::Validation(
                "Неизвестный статус доставки в канал".into(),
            )),
        }
    }
}

/// Подключённый канал соцсети мастера (в публичных DTO секретные токены никогда не возвращаются).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialAccount {
    pub id: Uuid,
    pub master_id: MasterId,
    pub platform: SocialPlatform,
    pub display_name: String,
    pub external_id: String,
    pub has_secondary_token: bool,
    pub token_expires_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Внутренняя запись аккаунта с зашифрованными токенами (строго для воркера публикации).
#[derive(Clone)]
pub struct SocialAccountSecrets {
    pub account: SocialAccount,
    pub access_token_enc: String,
    pub refresh_token_enc: Option<String>,
    pub secondary_token_enc: Option<String>,
}

impl fmt::Debug for SocialAccountSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocialAccountSecrets")
            .field("account", &self.account)
            .field("access_token_enc", &"[REDACTED]")
            .field("has_refresh_token", &self.refresh_token_enc.is_some())
            .field("has_secondary_token", &self.secondary_token_enc.is_some())
            .finish()
    }
}

#[derive(Clone)]
pub struct ConnectSocialAccountInput {
    pub platform: SocialPlatform,
    pub display_name: String,
    pub external_id: String,
    pub access_token_plain: String,
    pub refresh_token_plain: Option<String>,
    pub secondary_token_plain: Option<String>,
    pub token_expires_at: Option<DateTime<Utc>>,
}

impl fmt::Debug for ConnectSocialAccountInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectSocialAccountInput")
            .field("platform", &self.platform)
            .field("display_name", &self.display_name)
            .field("external_id", &self.external_id)
            .field("access_token_plain", &"[REDACTED]")
            .field("has_refresh_token", &self.refresh_token_plain.is_some())
            .field("has_secondary_token", &self.secondary_token_plain.is_some())
            .field("token_expires_at", &self.token_expires_at)
            .finish()
    }
}

/// Результат успешного OAuth-подключения бизнес-аккаунта Instagram.
#[derive(Clone)]
pub struct InstagramOAuthAccount {
    pub ig_user_id: String,
    pub display_name: String,
    pub long_lived_token: String,
    pub expires_at: DateTime<Utc>,
}

impl fmt::Debug for InstagramOAuthAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstagramOAuthAccount")
            .field("ig_user_id", &self.ig_user_id)
            .field("display_name", &self.display_name)
            .field("long_lived_token", &"[REDACTED]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

impl ConnectSocialAccountInput {
    pub fn validate(&self) -> Result<(String, String), DomainError> {
        let name = self.display_name.trim();
        if name.chars().count() < 2 || name.chars().count() > 120 {
            return Err(DomainError::Validation(
                "Название канала должно содержать от 2 до 120 символов".into(),
            ));
        }
        let ext = self.external_id.trim();
        if ext.is_empty() || ext.len() > 128 || ext.chars().any(char::is_whitespace) {
            return Err(DomainError::Validation(
                "Укажите корректный идентификатор канала, сообщества или аккаунта".into(),
            ));
        }
        match self.platform {
            SocialPlatform::TelegramChannel => {
                // Допускаем @username или числовой chat_id (-100...)
                let valid = (ext.starts_with('@') && ext.len() >= 5)
                    || ext.parse::<i64>().is_ok();
                if !valid {
                    return Err(DomainError::Validation(
                        "Укажите @username канала или числовой ID (например, -1001234567890)"
                            .into(),
                    ));
                }
            }
            SocialPlatform::TelegramStories => {
                if ext.len() < 4 {
                    return Err(DomainError::Validation(
                        "Укажите идентификатор Telegram Business подключения".into(),
                    ));
                }
            }
            SocialPlatform::VkGroup => {
                let normalized = ext.trim_start_matches('-');
                if normalized.is_empty() || !normalized.chars().all(|c| c.is_ascii_digit()) {
                    return Err(DomainError::Validation(
                        "ID сообщества ВКонтакте должен состоять из цифр".into(),
                    ));
                }
                if self.access_token_plain.trim().len() < 16 {
                    return Err(DomainError::Validation(
                        "Для сообщества ВКонтакте требуется ключ доступа сообщества".into(),
                    ));
                }
            }
            SocialPlatform::Instagram => {
                if !ext.chars().all(|c| c.is_ascii_digit()) {
                    return Err(DomainError::Validation(
                        "ID бизнес-аккаунта Instagram должен состоять из цифр".into(),
                    ));
                }
                if self.access_token_plain.trim().len() < 16 {
                    return Err(DomainError::Validation(
                        "Для Instagram требуется действующий токен доступа".into(),
                    ));
                }
            }
        }
        Ok((name.to_string(), ext.to_string()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialMediaAsset {
    pub id: Uuid,
    pub master_id: MasterId,
    pub s3_key: String,
    pub public_url: String,
    pub mime_type: String,
    pub media_kind: SocialMediaKind,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_sec: Option<i32>,
    pub is_uploaded: bool,
    pub expires_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PresignSocialMediaInput {
    pub mime_type: String,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_sec: Option<i32>,
}

impl PresignSocialMediaInput {
    pub fn validate(&self) -> Result<(SocialMediaKind, &'static str), DomainError> {
        let mime = self.mime_type.trim().to_ascii_lowercase();
        let (kind, ext) = match mime.as_str() {
            "image/jpeg" | "image/jpg" => (SocialMediaKind::Image, "jpg"),
            "image/png" => (SocialMediaKind::Image, "png"),
            "image/webp" => (SocialMediaKind::Image, "webp"),
            "video/mp4" => (SocialMediaKind::Video, "mp4"),
            "video/quicktime" => (SocialMediaKind::Video, "mov"),
            _ => {
                return Err(DomainError::Validation(
                    "Поддерживаются фото (JPEG, PNG, WebP) и видео (MP4, MOV)".into(),
                ));
            }
        };
        let max_bytes = match kind {
            SocialMediaKind::Image => MAX_SOCIAL_IMAGE_BYTES,
            SocialMediaKind::Video => MAX_SOCIAL_VIDEO_BYTES,
        };
        if self.size_bytes <= 0 || self.size_bytes > max_bytes {
            return Err(DomainError::Validation(format!(
                "Размер файла превышает допустимый предел ({} МБ)",
                max_bytes / (1024 * 1024)
            )));
        }
        validate_media_dimensions(self.width, self.height, self.duration_sec)?;
        Ok((kind, ext))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresignedSocialUpload {
    pub asset: SocialMediaAsset,
    pub upload_url: String,
    pub upload_method: String,
    pub direct_s3: bool,
}

#[derive(Debug, Clone)]
pub struct SocialPostTargetInput {
    pub social_account_id: Uuid,
    pub post_kind: SocialPostKind,
    pub caption_override: Option<String>,
    pub story_link_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CreateSocialPostInput {
    pub title: String,
    pub body: String,
    pub save_as_draft: bool,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub publish_to_clients: bool,
    pub client_target_qr_id: Option<Uuid>,
    pub media_ids: Vec<Uuid>,
    pub targets: Vec<SocialPostTargetInput>,
    pub created_by_agent: bool,
    pub idempotency_key: Option<String>,
}

impl CreateSocialPostInput {
    pub fn validate(&self, now: DateTime<Utc>) -> Result<(String, String, Option<String>), DomainError> {
        let title = self.title.trim();
        let body = self.body.trim();

        if self.publish_to_clients {
            // Строгий паритет с E07 (CreateAnnouncementInput::validate), чтобы фоновая рассылка не падала на валидации.
            if title.chars().count() < 3 || title.chars().count() > 120 {
                return Err(DomainError::Validation(
                    "Для рассылки клиентам заголовок должен содержать от 3 до 120 символов".into(),
                ));
            }
            if title.chars().any(char::is_control) {
                return Err(DomainError::Validation(
                    "Заголовок не должен содержать управляющие символы".into(),
                ));
            }
            if body.chars().count() < 5 || body.chars().count() > 2000 {
                return Err(DomainError::Validation(
                    "Для рассылки клиентам текст должен содержать от 5 до 2000 символов".into(),
                ));
            }
        } else {
            if title.chars().count() < 2 || title.chars().count() > 140 {
                return Err(DomainError::Validation(
                    "Заголовок публикации должен содержать от 2 до 140 символов".into(),
                ));
            }
            if body.is_empty() && self.media_ids.is_empty() {
                return Err(DomainError::Validation(
                    "Добавьте текст публикации или хотя бы один медиафайл".into(),
                ));
            }
            if body.chars().count() > 4096 {
                return Err(DomainError::Validation(
                    "Текст публикации не должен превышать 4096 символов".into(),
                ));
            }
        }
        if self.media_ids.len() > MAX_SOCIAL_MEDIA_PER_POST {
            return Err(DomainError::Validation(format!(
                "К одной публикации можно прикрепить не более {MAX_SOCIAL_MEDIA_PER_POST} медиафайлов"
            )));
        }
        if !self.save_as_draft && !self.publish_to_clients && self.targets.is_empty() {
            return Err(DomainError::Validation(
                "Выберите хотя бы один канал публикации (клиенты платформы или соцсети)".into(),
            ));
        }
        if let Some(sched) = self.scheduled_at {
            let max_allowed = now + Duration::days(MAX_SCHEDULE_HORIZON_DAYS);
            if sched > max_allowed {
                return Err(DomainError::Validation(format!(
                    "Планирование публикации доступно не более чем на {MAX_SCHEDULE_HORIZON_DAYS} дней вперёд"
                )));
            }
            if sched < now - Duration::minutes(5) {
                return Err(DomainError::Validation(
                    "Дата публикации не может быть в прошлом".into(),
                ));
            }
        }
        for t in &self.targets {
            if let Some(link) = t.story_link_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if !link.starts_with("https://") || link.len() > 512 || link.chars().any(char::is_whitespace) {
                    return Err(DomainError::Validation(
                        "Ссылка в истории должна начинаться с https://".into(),
                    ));
                }
            }
        }
        let norm_key = match self.idempotency_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) if k.chars().count() > 128 => {
                return Err(DomainError::Validation(
                    "Ключ идемпотентности не должен превышать 128 символов".into(),
                ));
            }
            Some(k) => Some(k.to_string()),
            None => None,
        };
        Ok((title.to_string(), body.to_string(), norm_key))
    }
}

#[derive(Debug, Clone)]
pub struct UpdateSocialPostInput {
    pub title: Option<String>,
    pub body: Option<String>,
    pub scheduled_at: Option<Option<DateTime<Utc>>>,
    pub approve_and_schedule: bool,
    pub media_ids: Option<Vec<Uuid>>,
    pub is_agent: bool,
    pub is_draft_only_agent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialPostTarget {
    pub id: Uuid,
    pub post_id: Uuid,
    pub social_account_id: Uuid,
    pub account_display_name: String,
    pub platform: SocialPlatform,
    pub post_kind: SocialPostKind,
    pub caption_override: Option<String>,
    pub story_link_url: Option<String>,
    pub status: SocialTargetStatus,
    pub external_container_id: Option<String>,
    pub external_post_id: Option<String>,
    pub external_url: Option<String>,
    pub error_message: Option<String>,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialPost {
    pub id: Uuid,
    pub master_id: MasterId,
    pub title: String,
    pub body: String,
    pub status: SocialPostStatus,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub publish_to_clients: bool,
    pub client_target_qr_id: Option<Uuid>,
    pub client_announcement_id: Option<Uuid>,
    pub media: Vec<SocialMediaAsset>,
    pub targets: Vec<SocialPostTarget>,
    pub created_by_agent: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy)]
pub struct SocialPostCursor {
    pub sort_at: DateTime<Utc>,
    pub id: Uuid,
}

#[derive(Debug, Clone)]
pub struct SocialPostPage {
    pub items: Vec<SocialPost>,
    pub next_cursor: Option<SocialPostCursor>,
}

/// Захваченная воркером задача публикации в конкретную соцсеть.
#[derive(Debug, Clone)]
pub struct ClaimedSocialJob {
    pub job_id: Uuid,
    pub job_type: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub post_id: Uuid,
    pub target_id: Option<Uuid>,
    pub master_id: MasterId,
}

/// Захваченная воркером outbox-задача удаления временного медиафайла из S3-буфера.
#[derive(Debug, Clone)]
pub struct ClaimedPurgeMediaJob {
    pub job_id: Uuid,
    pub asset_id: Uuid,
    pub s3_key: String,
    pub public_url: String,
    pub attempts: i32,
    pub max_attempts: i32,
}

/// Результат вызова внешнего коннектора соцсети.
#[derive(Debug, Clone)]
pub enum SocialPublishOutcome {
    Published {
        external_post_id: String,
        external_url: Option<String>,
    },
    /// Instagram видео/Reels контейнер обрабатывается асинхронно — перепланировать опрос.
    PendingContainer {
        container_id: String,
        poll_after_secs: i64,
    },
}

/// Порт шифрования токенов соцсетей (AES-256-GCM в infrastructure).
pub trait TokenCipherPort: Send + Sync {
    fn encrypt(&self, plaintext: &str) -> Result<String, DomainError>;
    fn decrypt(&self, ciphertext: &str) -> Result<String, DomainError>;
}

/// Порт временного S3-буфера медиа (presigned PUT + удаление сразу после публикации).
#[async_trait]
pub trait SocialMediaStoragePort: Send + Sync {
    /// Возвращает (public_url, upload_url, direct_s3).
    fn prepare_presigned_upload(
        &self,
        asset_id: Uuid,
        s3_key: &str,
        mime_type: &str,
    ) -> Result<(String, String, bool), DomainError>;

    /// Принимает загрузку через локальный fallback (когда внешний S3/R2 не задан).
    async fn store_fallback_bytes(
        &self,
        asset_id: Uuid,
        s3_key: &str,
        mime_type: &str,
        bytes: Vec<u8>,
    ) -> Result<String, DomainError>;

    /// Проверяет фактическое наличие и размер объекта во внешнем S3 (HEAD);
    /// при превышении лимита сразу удаляет объект и возвращает Validation.
    async fn verify_uploaded_object(
        &self,
        s3_key: &str,
        max_bytes: i64,
    ) -> Result<Option<i64>, DomainError>;

    /// Немедленно удаляет временный файл из S3-буфера (или локального fallback).
    async fn delete_buffer_object(&self, s3_key: &str, public_url: &str) -> Result<(), DomainError>;

    /// Возвращает актуальный HTTPS-URL для доставки во внешние соцсети (публичный URL
    /// или свежий SigV4 Presigned GET URL для приватного R2-бакета).
    fn resolve_delivery_url(
        &self,
        s3_key: &str,
        fallback_public_url: &str,
        expires_secs: u64,
    ) -> String;

    /// Признак того, что настроен внешний S3/R2 (нужно для Instagram).
    fn is_external_s3_configured(&self) -> bool;
}

/// Порт нативных коннекторов соцсетей (Telegram-канал, Telegram Stories, ВК, Instagram).
#[async_trait]
pub trait SocialPublisherPort: Send + Sync {
    async fn publish_target(
        &self,
        post: &SocialPost,
        target: &SocialPostTarget,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        decrypted_secondary: Option<&str>,
    ) -> Result<SocialPublishOutcome, String>;

    async fn poll_instagram_container(
        &self,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        container_id: &str,
    ) -> Result<SocialPublishOutcome, String>;

    /// Обновляет истекающий токен (VK ID 1ч, Instagram 60дн); возвращает (new_access, new_refresh, new_expires_at).
    async fn refresh_account_token(
        &self,
        account: &SocialAccountSecrets,
        decrypted_access: &str,
        decrypted_refresh: Option<&str>,
        decrypted_secondary: Option<&str>,
    ) -> Result<Option<(String, Option<String>, DateTime<Utc>)>, String>;

    /// Возвращает URL авторизации Instagram Business OAuth (None, если ключи не заданы).
    fn instagram_oauth_start_url(&self, state: &str, redirect_uri: &str) -> Option<String>;

    /// Обменивает код OAuth Instagram на 60-дневный долгоживущий токен и профиль аккаунта.
    async fn exchange_instagram_oauth_code(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<InstagramOAuthAccount, String>;
}

#[async_trait]
pub trait SocialRepoPort: Send + Sync {
    async fn list_accounts(&self, master_id: MasterId) -> Result<Vec<SocialAccount>, DomainError>;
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
    ) -> Result<SocialAccount, DomainError>;
    async fn delete_account(
        &self,
        master_id: MasterId,
        account_id: Uuid,
    ) -> Result<bool, DomainError>;
    async fn load_account_secrets(
        &self,
        master_id: MasterId,
        account_id: Uuid,
    ) -> Result<Option<SocialAccountSecrets>, DomainError>;
    async fn list_expiring_accounts(
        &self,
        before: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<SocialAccountSecrets>, DomainError>;
    async fn update_account_tokens(
        &self,
        account_id: Uuid,
        access_token_enc: Option<&str>,
        refresh_token_enc: Option<&str>,
        secondary_token_enc: Option<&str>,
        token_expires_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn create_media_asset(
        &self,
        asset: &SocialMediaAsset,
    ) -> Result<SocialMediaAsset, DomainError>;
    async fn confirm_media_asset(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
        public_url_override: Option<&str>,
        size_bytes_override: Option<i64>,
        width: Option<i32>,
        height: Option<i32>,
        duration_sec: Option<i32>,
    ) -> Result<SocialMediaAsset, DomainError>;
    async fn get_media_asset_for_master(
        &self,
        master_id: MasterId,
        asset_id: Uuid,
    ) -> Result<Option<SocialMediaAsset>, DomainError>;
    async fn enqueue_expired_social_media_purges(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<usize, DomainError>;
    async fn claim_purge_media_jobs(
        &self,
        limit: i64,
    ) -> Result<Vec<ClaimedPurgeMediaJob>, DomainError>;
    async fn mark_purge_media_done(&self, job_id: Uuid, asset_id: Uuid) -> Result<(), DomainError>;
    async fn mark_purge_media_failed(
        &self,
        job_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        err: &str,
    ) -> Result<(), DomainError>;

    async fn create_post(
        &self,
        master_id: MasterId,
        input: &CreateSocialPostInput,
        title: &str,
        body: &str,
        idempotency_key: Option<&str>,
    ) -> Result<SocialPost, DomainError>;
    async fn get_post_for_master(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<Option<SocialPost>, DomainError>;
    async fn list_posts(
        &self,
        master_id: MasterId,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        cursor: Option<SocialPostCursor>,
        limit: i64,
    ) -> Result<SocialPostPage, DomainError>;
    async fn update_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
        input: &UpdateSocialPostInput,
    ) -> Result<SocialPost, DomainError>;
    async fn cancel_post(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError>;
    async fn retry_failed_targets(
        &self,
        master_id: MasterId,
        post_id: Uuid,
    ) -> Result<SocialPost, DomainError>;

    // Воркер планировщика и очистки S3-буфера
    async fn claim_social_jobs(&self, limit: i64) -> Result<Vec<ClaimedSocialJob>, DomainError>;
    async fn mark_social_job_discarded(
        &self,
        job_id: Uuid,
        reason: &str,
    ) -> Result<(), DomainError>;
    async fn load_post_internal(&self, post_id: Uuid) -> Result<Option<SocialPost>, DomainError>;
    async fn mark_target_container_pending(
        &self,
        job_id: Uuid,
        target_id: Uuid,
        container_id: &str,
        poll_after_secs: i64,
    ) -> Result<(), DomainError>;
    async fn mark_target_published(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        target_id: Uuid,
        external_post_id: &str,
        external_url: Option<&str>,
    ) -> Result<(), DomainError>;
    async fn mark_target_failed(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        target_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_message: &str,
    ) -> Result<bool, DomainError>;
    async fn mark_client_broadcast_done(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        announcement_id: Uuid,
    ) -> Result<(), DomainError>;
    async fn mark_client_broadcast_failed(
        &self,
        job_id: Uuid,
        post_id: Uuid,
        attempts: i32,
        max_attempts: i32,
        error_code: &str,
    ) -> Result<bool, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_14_day_schedule_horizon() {
        let now = Utc::now();
        let base = CreateSocialPostInput {
            title: "Новый обжиг".into(),
            body: "В субботу достаём кружки из печи.".into(),
            save_as_draft: false,
            scheduled_at: Some(now + Duration::days(15)),
            publish_to_clients: true,
            client_target_qr_id: None,
            media_ids: vec![],
            targets: vec![],
            created_by_agent: false,
            idempotency_key: None,
        };
        assert!(base.validate(now).is_err());

        let valid = CreateSocialPostInput {
            scheduled_at: Some(now + Duration::days(13)),
            ..base
        };
        assert!(valid.validate(now).is_ok());
    }

    #[test]
    fn validates_media_limits_and_kinds() {
        let ok_img = PresignSocialMediaInput {
            mime_type: "image/webp".into(),
            size_bytes: 250_000,
            width: Some(1080),
            height: Some(1920),
            duration_sec: None,
        };
        assert_eq!(ok_img.validate().unwrap(), (SocialMediaKind::Image, "webp"));

        let too_big_vid = PresignSocialMediaInput {
            mime_type: "video/mp4".into(),
            size_bytes: 55 * 1024 * 1024,
            width: Some(1080),
            height: Some(1920),
            duration_sec: Some(45),
        };
        assert!(too_big_vid.validate().is_err());
    }

    #[test]
    fn extracts_width_height_and_duration_from_mp4_atoms() {
        let mut buf = vec![0u8; 160];
        buf[8..12].copy_from_slice(b"mvhd");
        buf[12] = 0;
        buf[24..28].copy_from_slice(&1000u32.to_be_bytes());
        buf[28..32].copy_from_slice(&45_000u32.to_be_bytes());

        buf[40..44].copy_from_slice(b"tkhd");
        buf[44] = 0;
        let base = 40 + 80;
        buf[base..base + 4].copy_from_slice(&(1080u32 << 16).to_be_bytes());
        buf[base + 4..base + 8].copy_from_slice(&(1920u32 << 16).to_be_bytes());

        let meta = parse_mp4_meta(&buf);
        assert_eq!(meta.width, Some(1080));
        assert_eq!(meta.height, Some(1920));
        assert_eq!(meta.duration_sec, Some(45));
    }

    #[test]
    fn rejects_invalid_media_dimensions() {
        assert!(validate_media_dimensions(Some(0), Some(1080), None).is_err());
        assert!(validate_media_dimensions(Some(1080), Some(-5), None).is_err());
        assert!(validate_media_dimensions(Some(1080), Some(1920), Some(-1)).is_err());
        assert!(validate_media_dimensions(Some(1080), Some(1920), Some(30)).is_ok());
    }
}
