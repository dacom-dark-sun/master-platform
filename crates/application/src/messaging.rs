//! Срез messaging (E07): каналы уведомлений, привязка ботов, очередь jobs и анонсы.

use chrono::{Duration, Utc};
use master_platform_domain::identity::CryptoPort;
use master_platform_domain::messaging::{
    AnnouncementCursor, AnnouncementPage, BindChannelStart, ChannelType, ClientAnnouncementPage,
    CreateAnnouncementInput, CreatedAnnouncementBatch, JobTickSummary, MessagingRepoPort,
    NotificationChannelState, NotificationDispatcherPort, WebPushSubscriptionInput,
    BIND_TOKEN_TTL_MINUTES,
};
use master_platform_domain::realtime::{EventPublisherPort, RealtimePayload};
use master_platform_domain::{DomainError, MasterId, UserId};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct BotHandles {
    pub telegram_username: String,
    pub vk_group_handle: String,
    pub max_bot_handle: String,
    pub public_url: String,
    pub dev_sandbox: bool,
}

pub struct MessagingService {
    repo: Arc<dyn MessagingRepoPort>,
    dispatcher: Arc<dyn NotificationDispatcherPort>,
    crypto: Arc<dyn CryptoPort>,
    realtime: Arc<dyn EventPublisherPort>,
    bots: BotHandles,
    unsubscribe_signer: Arc<dyn Fn(MasterId, UserId) -> Result<String, DomainError> + Send + Sync>,
    unsubscribe_verifier:
        Arc<dyn Fn(&str) -> Result<(MasterId, UserId), DomainError> + Send + Sync>,
}

impl MessagingService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn MessagingRepoPort>,
        dispatcher: Arc<dyn NotificationDispatcherPort>,
        crypto: Arc<dyn CryptoPort>,
        realtime: Arc<dyn EventPublisherPort>,
        bots: BotHandles,
        unsubscribe_signer: Arc<
            dyn Fn(MasterId, UserId) -> Result<String, DomainError> + Send + Sync,
        >,
        unsubscribe_verifier: Arc<
            dyn Fn(&str) -> Result<(MasterId, UserId), DomainError> + Send + Sync,
        >,
    ) -> Self {
        Self {
            repo,
            dispatcher,
            crypto,
            realtime,
            bots,
            unsubscribe_signer,
            unsubscribe_verifier,
        }
    }

    pub fn verify_unsubscribe_token(&self, token: &str) -> Result<(MasterId, UserId), DomainError> {
        (self.unsubscribe_verifier)(token)
    }

    pub async fn list_channels(
        &self,
        user_id: UserId,
    ) -> Result<Vec<NotificationChannelState>, DomainError> {
        self.repo.list_channels(user_id).await
    }

    pub async fn start_bot_bind(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
    ) -> Result<BindChannelStart, DomainError> {
        if !channel_type.is_bot_channel() {
            return Err(DomainError::Validation(
                "Привязка по ссылке поддерживается только для Telegram, ВКонтакте и MAX".into(),
            ));
        }

        let raw_token = self.crypto.generate_session_token();
        let token_hash = self.crypto.hash_secret(&raw_token);
        let expires_at = Utc::now() + Duration::minutes(BIND_TOKEN_TTL_MINUTES);

        self.repo
            .create_bind_token(user_id, channel_type, &token_hash, expires_at)
            .await?;

        let (bot_handle, deep_link) = match channel_type {
            ChannelType::Telegram => {
                let handle = self.bots.telegram_username.trim_start_matches('@');
                (
                    format!("@{handle}"),
                    format!("https://t.me/{handle}?start={raw_token}"),
                )
            }
            ChannelType::Vk => {
                let handle = self.bots.vk_group_handle.trim_start_matches('@');
                (
                    format!("vk.me/{handle}"),
                    format!("https://vk.me/{handle}?ref={raw_token}"),
                )
            }
            ChannelType::Max => {
                let handle = self.bots.max_bot_handle.trim_start_matches('@');
                (
                    format!("@{handle}"),
                    format!("https://max.ru/{handle}?start={raw_token}"),
                )
            }
            _ => unreachable!("guarded by is_bot_channel"),
        };

        Ok(BindChannelStart {
            channel_type,
            deep_link,
            bot_handle,
            expires_at,
            sandbox_token: if self.bots.dev_sandbox {
                Some(raw_token)
            } else {
                None
            },
        })
    }

    pub async fn complete_bot_bind(
        &self,
        channel_type: ChannelType,
        raw_token: &str,
        external_chat_id: &str,
    ) -> Result<bool, DomainError> {
        let token = raw_token.trim();
        let chat_id = external_chat_id.trim();
        if token.is_empty() || chat_id.is_empty() || chat_id.len() > 128 {
            return Ok(false);
        }
        let token_hash = self.crypto.hash_secret(token);
        let user_id = self
            .repo
            .consume_bind_token_and_connect(channel_type, &token_hash, chat_id)
            .await?;
        Ok(user_id.is_some())
    }

    pub async fn toggle_channel(
        &self,
        user_id: UserId,
        channel_type: ChannelType,
        enabled: bool,
        email_verified: bool,
    ) -> Result<NotificationChannelState, DomainError> {
        self.repo
            .toggle_channel(user_id, channel_type, enabled, email_verified)
            .await
    }

    pub async fn register_web_push(
        &self,
        user_id: UserId,
        input: &WebPushSubscriptionInput,
    ) -> Result<NotificationChannelState, DomainError> {
        input.validate()?;
        self.repo.upsert_web_push(user_id, input).await
    }

    pub async fn create_announcement(
        &self,
        master_id: MasterId,
        input: CreateAnnouncementInput,
    ) -> Result<CreatedAnnouncementBatch, DomainError> {
        let (title, body, normalized_key) = input.validate()?;
        let batch = self
            .repo
            .create_announcement_and_enqueue(
                master_id,
                &title,
                &body,
                input.target_qr_id,
                normalized_key.as_deref(),
            )
            .await?;

        if !batch.deduplicated {
            for recipient_user_id in &batch.recipient_user_ids {
                let _ = self
                    .realtime
                    .publish(
                        *recipient_user_id,
                        "announcement.published",
                        RealtimePayload::AnnouncementPublished {
                            master_id: master_id.0,
                            announcement_id: batch.announcement.id,
                        },
                    )
                    .await;
            }
        }

        Ok(batch)
    }

    pub async fn list_master_announcements(
        &self,
        master_id: MasterId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<AnnouncementPage, DomainError> {
        let bounded = limit.clamp(1, 50);
        self.repo
            .list_master_announcements(master_id, cursor, bounded)
            .await
    }

    pub async fn list_client_announcements(
        &self,
        user_id: UserId,
        cursor: Option<AnnouncementCursor>,
        limit: i64,
    ) -> Result<ClientAnnouncementPage, DomainError> {
        let bounded = limit.clamp(1, 50);
        self.repo
            .list_client_announcements(user_id, cursor, bounded)
            .await
    }

    pub async fn set_master_unsubscribe(
        &self,
        user_id: UserId,
        master_id: MasterId,
        unsubscribed: bool,
    ) -> Result<(), DomainError> {
        self.repo
            .set_master_unsubscribe(user_id, master_id, unsubscribed)
            .await
    }

    /// Выполняет один шаг фонового воркера доставки (`FOR UPDATE SKIP LOCKED`, backoff, дедупликация).
    pub async fn process_pending_jobs_once(&self, batch_limit: i64) -> Result<JobTickSummary, DomainError> {
        if let Err(err) = self.repo.reclaim_stale_jobs().await {
            return Err(err);
        }
        let jobs = self.repo.claim_delivery_jobs(batch_limit.clamp(1, 50)).await?;
        let mut summary = JobTickSummary {
            claimed: jobs.len(),
            ..Default::default()
        };

        let base_url = self.bots.public_url.trim_end_matches('/');
        for job in jobs {
            let unsub_token = match (self.unsubscribe_signer)(job.master_id, job.user_id) {
                Ok(t) => t,
                Err(_) => {
                    let retry = self
                        .repo
                        .mark_delivery_job_failed(
                            job.job_id,
                            job.delivery_id,
                            job.attempts,
                            job.max_attempts,
                            "UNSUB_SIGN_ERROR",
                        )
                        .await?;
                    if retry {
                        summary.retried += 1;
                    } else {
                        summary.failed += 1;
                    }
                    continue;
                }
            };
            let unsubscribe_url = format!("{base_url}/unsubscribe/{unsub_token}");

            match self.dispatcher.dispatch(&job, &unsubscribe_url).await {
                Ok(()) => {
                    self.repo
                        .mark_delivery_job_succeeded(
                            job.job_id,
                            job.delivery_id,
                            job.announcement_id,
                        )
                        .await?;
                    summary.succeeded += 1;
                }
                Err(err_code) => {
                    let retry = self
                        .repo
                        .mark_delivery_job_failed(
                            job.job_id,
                            job.delivery_id,
                            job.attempts,
                            job.max_attempts,
                            &err_code,
                        )
                        .await?;
                    if retry {
                        summary.retried += 1;
                    } else {
                        summary.failed += 1;
                    }
                }
            }
        }

        Ok(summary)
    }
}
