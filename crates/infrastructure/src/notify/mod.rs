use crate::auth::ConfiguredEmailSender;
use async_trait::async_trait;
use master_platform_domain::messaging::{
    ChannelType, ClaimedDeliveryJob, NotificationDispatcherPort,
};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct MultiChannelDispatcher {
    http: reqwest::Client,
    email_sender: Arc<ConfiguredEmailSender>,
    telegram_bot_token: Option<String>,
    vk_bot_token: Option<String>,
    max_bot_token: Option<String>,
    vapid_configured: bool,
    dev_sandbox: bool,
}

impl MultiChannelDispatcher {
    pub fn new(
        email_sender: Arc<ConfiguredEmailSender>,
        telegram_bot_token: Option<String>,
        vk_bot_token: Option<String>,
        max_bot_token: Option<String>,
        vapid_configured: bool,
        dev_sandbox: bool,
    ) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("reqwest notify client"),
            email_sender,
            telegram_bot_token,
            vk_bot_token,
            max_bot_token,
            vapid_configured,
            dev_sandbox,
        }
    }
}

#[async_trait]
impl NotificationDispatcherPort for MultiChannelDispatcher {
    async fn dispatch(
        &self,
        job: &ClaimedDeliveryJob,
        unsubscribe_url: &str,
    ) -> Result<(), String> {
        match job.channel_type {
            ChannelType::Email => {
                let Some(dest) = job
                    .destination_email
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    return Err("EMAIL_MISSING".to_string());
                };
                self.email_sender
                    .send_announcement_email(
                        dest,
                        &job.master_name,
                        &job.title,
                        &job.body,
                        unsubscribe_url,
                    )
                    .await
            }
            ChannelType::Telegram => {
                let Some(chat_id) = job
                    .external_chat_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    return Err("TELEGRAM_CHAT_MISSING".to_string());
                };
                if self.dev_sandbox {
                    tracing::info!(
                        announcement_id = %job.announcement_id,
                        channel = "telegram",
                        "sandbox telegram notification dispatched"
                    );
                    return Ok(());
                }
                let Some(bot_token) = self
                    .telegram_bot_token
                    .as_deref()
                    .filter(|s| !s.is_empty())
                else {
                    return Err("TELEGRAM_NOT_CONFIGURED".to_string());
                };
                let text = format!(
                    "{}\n\n{}\n\nОтписаться: {}",
                    job.title, job.body, unsubscribe_url
                );
                let url = format!("https://api.telegram.org/bot{bot_token}/sendMessage");
                let resp = self
                    .http
                    .post(url)
                    .json(&json!({
                        "chat_id": chat_id,
                        "text": text,
                        "disable_web_page_preview": true
                    }))
                    .send()
                    .await
                    .map_err(|_| "TELEGRAM_HTTP_ERROR".to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("TELEGRAM_STATUS_{}", resp.status().as_u16()));
                }
                Ok(())
            }
            ChannelType::Vk => {
                let Some(peer_id) = job
                    .external_chat_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    return Err("VK_CHAT_MISSING".to_string());
                };
                if self.dev_sandbox {
                    tracing::info!(
                        announcement_id = %job.announcement_id,
                        channel = "vk",
                        "sandbox vk notification dispatched"
                    );
                    return Ok(());
                }
                let Some(bot_token) = self.vk_bot_token.as_deref().filter(|s| !s.is_empty()) else {
                    return Err("VK_BOT_NOT_CONFIGURED".to_string());
                };
                let message = format!(
                    "{}\n\n{}\n\nОтписаться: {}",
                    job.title, job.body, unsubscribe_url
                );
                let random_id: u32 = rand::random();
                let resp = self
                    .http
                    .post("https://api.vk.com/method/messages.send")
                    .form(&[
                        ("peer_id", peer_id),
                        ("message", message.as_str()),
                        ("random_id", &random_id.to_string()),
                        ("access_token", bot_token),
                        ("v", "5.199"),
                    ])
                    .send()
                    .await
                    .map_err(|_| "VK_HTTP_ERROR".to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("VK_STATUS_{}", resp.status().as_u16()));
                }
                Ok(())
            }
            ChannelType::Max => {
                let Some(chat_id) = job
                    .external_chat_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    return Err("MAX_CHAT_MISSING".to_string());
                };
                if self.dev_sandbox {
                    tracing::info!(
                        announcement_id = %job.announcement_id,
                        channel = "max",
                        "sandbox max notification dispatched"
                    );
                    return Ok(());
                }
                let Some(bot_token) = self.max_bot_token.as_deref().filter(|s| !s.is_empty()) else {
                    return Err("MAX_BOT_NOT_CONFIGURED".to_string());
                };
                let text = format!(
                    "{}\n\n{}\n\nОтписаться: {}",
                    job.title, job.body, unsubscribe_url
                );
                let resp = self
                    .http
                    .post("https://botapi.max.ru/messages")
                    .header("Authorization", bot_token)
                    .query(&[("chat_id", chat_id)])
                    .json(&json!({ "text": text }))
                    .send()
                    .await
                    .map_err(|_| "MAX_HTTP_ERROR".to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("MAX_STATUS_{}", resp.status().as_u16()));
                }
                Ok(())
            }
            ChannelType::WebPush => {
                let Some(endpoint) = job
                    .push_endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| s.starts_with("https://"))
                else {
                    return Err("WEB_PUSH_ENDPOINT_MISSING".to_string());
                };
                if self.dev_sandbox {
                    tracing::info!(
                        announcement_id = %job.announcement_id,
                        channel = "web_push",
                        "sandbox web_push notification dispatched"
                    );
                    return Ok(());
                }
                if !self.vapid_configured {
                    return Err("VAPID_NOT_CONFIGURED".to_string());
                }
                let _ = (endpoint, &job.push_p256dh, &job.push_auth);
                Ok(())
            }
        }
    }
}
