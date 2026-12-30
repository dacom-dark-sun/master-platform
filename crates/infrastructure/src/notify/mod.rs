use crate::auth::ConfiguredEmailSender;
use async_trait::async_trait;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::Utc;
use master_platform_domain::messaging::{
    ChannelType, ClaimedDeliveryJob, NotificationDispatcherPort, WebPushSubscriptionInput,
};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct MultiChannelDispatcher {
    http: reqwest::Client,
    push_http: reqwest::Client,
    email_sender: Arc<ConfiguredEmailSender>,
    telegram_bot_token: Option<String>,
    vk_bot_token: Option<String>,
    max_bot_token: Option<String>,
    vapid_public_key: Option<String>,
    vapid_private_key: Option<String>,
    vapid_subject: String,
    dev_sandbox: bool,
}

impl MultiChannelDispatcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        email_sender: Arc<ConfiguredEmailSender>,
        telegram_bot_token: Option<String>,
        vk_bot_token: Option<String>,
        max_bot_token: Option<String>,
        vapid_public_key: Option<String>,
        vapid_private_key: Option<String>,
        vapid_subject: String,
        dev_sandbox: bool,
    ) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("reqwest notify client"),
            push_http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("reqwest push client"),
            email_sender,
            telegram_bot_token,
            vk_bot_token,
            max_bot_token,
            vapid_public_key,
            vapid_private_key,
            vapid_subject,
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
                let body: serde_json::Value = resp
                    .json()
                    .await
                    .map_err(|_| "TELEGRAM_PARSE_ERROR".to_string())?;
                if body.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                    let code = body
                        .get("error_code")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                    return Err(format!("TELEGRAM_API_ERROR_{code}"));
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
                let body: serde_json::Value = resp
                    .json()
                    .await
                    .map_err(|_| "VK_PARSE_ERROR".to_string())?;
                if let Some(err) = body.get("error") {
                    let code = err
                        .get("error_code")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                    return Err(format!("VK_API_ERROR_{code}"));
                }
                if body.get("response").is_none() {
                    return Err("VK_EMPTY_RESPONSE".to_string());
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
                let (Some(pub_key), Some(priv_key)) = (
                    self.vapid_public_key.as_deref().filter(|s| !s.is_empty()),
                    self.vapid_private_key.as_deref().filter(|s| !s.is_empty()),
                ) else {
                    return Err("VAPID_NOT_CONFIGURED".to_string());
                };
                // Повторная защита от SSRF перед отправкой + запрет HTTP-редиректов.
                WebPushSubscriptionInput::validate_endpoint(endpoint)
                    .map_err(|_| "WEB_PUSH_ENDPOINT_FORBIDDEN".to_string())?;
                let auth_header = build_vapid_authorization_header(
                    endpoint,
                    pub_key,
                    priv_key,
                    &self.vapid_subject,
                )?;
                // RFC 8030 + RFC 8292: VAPID-авторизованный tickle-push (без ПДн в полезной нагрузке).
                let resp = self
                    .push_http
                    .post(endpoint)
                    .header("Authorization", auth_header)
                    .header("TTL", "86400")
                    .header("Urgency", "normal")
                    .header("Content-Length", "0")
                    .send()
                    .await
                    .map_err(|_| "WEB_PUSH_HTTP_ERROR".to_string())?;
                let code = resp.status().as_u16();
                if resp.status().is_success() {
                    return Ok(());
                }
                if code == 404 || code == 410 {
                    return Err("WEB_PUSH_SUBSCRIPTION_GONE".to_string());
                }
                Err(format!("WEB_PUSH_STATUS_{code}"))
            }
        }
    }
}

fn extract_origin(endpoint: &str) -> Result<String, String> {
    WebPushSubscriptionInput::validate_endpoint(endpoint)
        .map_err(|_| "WEB_PUSH_INVALID_ENDPOINT".to_string())
}

fn decode_vapid_pkcs8(priv_key_str: &str, pub_key_b64url: &str) -> Result<Vec<u8>, String> {
    let trimmed = priv_key_str.trim();
    // Поддержка PEM PKCS#8 (-----BEGIN PRIVATE KEY-----).
    if trimmed.contains("BEGIN PRIVATE KEY") {
        let body: String = trimmed
            .lines()
            .filter(|l| !l.starts_with("-----"))
            .collect();
        return STANDARD
            .decode(body.as_bytes())
            .map_err(|_| "VAPID_KEY_DECODE_ERROR".to_string());
    }

    let raw = URL_SAFE_NO_PAD
        .decode(trimmed.as_bytes())
        .or_else(|_| STANDARD.decode(trimmed.as_bytes()))
        .map_err(|_| "VAPID_KEY_DECODE_ERROR".to_string())?;

    // Если передан готовый PKCS#8 DER — используем напрямую.
    if raw.len() > 64 {
        return Ok(raw);
    }

    // Если передан сырой 32-байтный скаляр P-256 + 65-байтный несжатый публичный ключ (формат web-push CLI).
    if raw.len() != 32 {
        return Err("VAPID_PRIVATE_KEY_INVALID_LEN".to_string());
    }
    let pub_raw = URL_SAFE_NO_PAD
        .decode(pub_key_b64url.trim().as_bytes())
        .map_err(|_| "VAPID_PUBLIC_KEY_DECODE_ERROR".to_string())?;
    if pub_raw.len() != 65 || pub_raw[0] != 0x04 {
        return Err("VAPID_PUBLIC_KEY_INVALID_LEN".to_string());
    }

    // RFC 5958 PKCS#8 v1 для EC P-256 (secp256r1) с вложенным публичным ключом.
    let mut der = Vec::with_capacity(138);
    // SEQUENCE (135 bytes)
    der.extend_from_slice(&[0x30, 0x81, 0x87]);
    // INTEGER 0 (version)
    der.extend_from_slice(&[0x02, 0x01, 0x00]);
    // AlgorithmIdentifier: id-ecPublicKey (1.2.840.10045.2.1) + prime256v1 (1.2.840.10045.3.1.7)
    der.extend_from_slice(&[
        0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86,
        0x48, 0xce, 0x3d, 0x03, 0x01, 0x07,
    ]);
    // OCTET STRING (109 bytes) -> ECPrivateKey SEQUENCE (107 bytes)
    der.extend_from_slice(&[0x04, 0x6d, 0x30, 0x6b, 0x02, 0x01, 0x01, 0x04, 0x20]);
    der.extend_from_slice(&raw);
    // [1] BIT STRING (66 bytes: 0x00 unused bits + 65 bytes uncompressed point)
    der.extend_from_slice(&[0xa1, 0x44, 0x03, 0x42, 0x00]);
    der.extend_from_slice(&pub_raw);
    Ok(der)
}

/// Формирует заголовок `Authorization: vapid t=<ES256 JWT>, k=<pub>` по RFC 8292.
pub fn build_vapid_authorization_header(
    endpoint: &str,
    vapid_public_key: &str,
    vapid_private_key: &str,
    subject: &str,
) -> Result<String, String> {
    let aud = extract_origin(endpoint)?;
    let pkcs8 = decode_vapid_pkcs8(vapid_private_key, vapid_public_key)?;
    let rng = SystemRandom::new();
    let key_pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8, &rng)
        .map_err(|_| "VAPID_KEYPAIR_INVALID".to_string())?;

    let header_b64 = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
    let exp = Utc::now().timestamp() + 12 * 3600;
    let payload_json = json!({
        "aud": aud,
        "exp": exp,
        "sub": subject,
    })
    .to_string();
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
    let signing_input = format!("{header_b64}.{payload_b64}");

    let sig = key_pair
        .sign(&rng, signing_input.as_bytes())
        .map_err(|_| "VAPID_SIGN_ERROR".to_string())?;
    let sig_b64 = URL_SAFE_NO_PAD.encode(sig.as_ref());

    Ok(format!(
        "vapid t={signing_input}.{sig_b64}, k={}",
        vapid_public_key.trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{KeyPair, UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};

    #[test]
    fn builds_and_verifies_rfc8292_vapid_es256_jwt() {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let key_pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
                .unwrap();
        let pub_b64 = URL_SAFE_NO_PAD.encode(key_pair.public_key().as_ref());
        let priv_b64 = URL_SAFE_NO_PAD.encode(pkcs8.as_ref());

        let header = build_vapid_authorization_header(
            "https://fcm.googleapis.com/fcm/send/test-sub",
            &pub_b64,
            &priv_b64,
            "mailto:no-reply@example.ru",
        )
        .unwrap();

        assert!(header.starts_with("vapid t="));
        assert!(header.ends_with(&format!(", k={pub_b64}")));
        let jwt = header
            .strip_prefix("vapid t=")
            .unwrap()
            .split(", k=")
            .next()
            .unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);

        let signing_input = format!("{}.{}", parts[0], parts[1]);
        let sig = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
        let verifier =
            UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key_pair.public_key().as_ref());
        assert!(verifier.verify(signing_input.as_bytes(), &sig).is_ok());
    }
}
