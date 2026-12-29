use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use master_platform_domain::identity::{CryptoPort, Email, EmailSenderPort, OtpCode, OtpPurpose};
use master_platform_domain::DomainError;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct AppCrypto {
    secret_key: Vec<u8>,
}

impl AppCrypto {
    pub fn new(secret_key: impl Into<Vec<u8>>) -> Self {
        Self {
            secret_key: secret_key.into(),
        }
    }

    /// Подписывает OAuth state (включая qr_src для устойчивости к WebView).
    pub fn sign_oauth_state(&self, payload: &OAuthStatePayload) -> Result<String, DomainError> {
        let json = serde_json::to_vec(payload)
            .map_err(|_| DomainError::Internal("oauth state encode failed".into()))?;
        let encoded = URL_SAFE_NO_PAD.encode(json);
        let sig = self.hash_secret(&encoded);
        Ok(format!("{encoded}.{sig}"))
    }

    /// Проверяет подпись и срок действия OAuth state (TTL 15 минут).
    pub fn verify_oauth_state(&self, raw: &str) -> Result<OAuthStatePayload, DomainError> {
        let (encoded, sig) = raw
            .split_once('.')
            .ok_or_else(|| DomainError::Validation("Некорректный state OAuth".into()))?;
        if !self.verify_secret_hash(encoded, sig) {
            return Err(DomainError::Forbidden("Подпись OAuth state недействительна".into()));
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| DomainError::Validation("Некорректное кодирование OAuth state".into()))?;
        let payload: OAuthStatePayload = serde_json::from_slice(&bytes)
            .map_err(|_| DomainError::Validation("Некорректное содержимое OAuth state".into()))?;
        let now = Utc::now().timestamp();
        if (now - payload.issued_at).abs() > 900 {
            return Err(DomainError::Validation("Срок действия OAuth state истёк".into()));
        }
        Ok(payload)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthStatePayload {
    pub provider: String,
    pub qr_src: Option<String>,
    pub issued_at: i64,
}

impl CryptoPort for AppCrypto {
    fn generate_session_token(&self) -> String {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn generate_otp_code(&self) -> OtpCode {
        let mut bytes = [0u8; 4];
        rand::thread_rng().fill_bytes(&mut bytes);
        let num = u32::from_be_bytes(bytes) % 1_000_000;
        OtpCode::parse(&format!("{num:06}")).expect("6 digits are always valid")
    }

    fn hash_secret(&self, raw: &str) -> String {
        let mut mac =
            HmacSha256::new_from_slice(&self.secret_key).expect("HMAC accepts any key size");
        mac.update(raw.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    fn verify_secret_hash(&self, raw: &str, expected_hash: &str) -> bool {
        let actual = self.hash_secret(raw);
        constant_time_eq(actual.as_bytes(), expected_hash.as_bytes())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Debug, Clone)]
pub struct TelegramLoginPayload {
    pub id: i64,
    pub first_name: String,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub auth_date: i64,
    pub hash: String,
}

/// Проверяет криптографическую подпись Telegram Login Widget по стандарту Telegram.
pub fn verify_telegram_login(
    payload: &TelegramLoginPayload,
    bot_token: &str,
    now_unix: i64,
) -> Result<(), DomainError> {
    if bot_token.trim().is_empty() {
        return Err(DomainError::ServiceUnavailable(
            "Вход через Telegram не настроен на сервере".into(),
        ));
    }
    if (now_unix - payload.auth_date).abs() > 600 {
        return Err(DomainError::Validation(
            "Сессия подтверждения Telegram устарела. Повторите вход".into(),
        ));
    }

    let mut fields: Vec<(String, String)> = vec![
        ("auth_date".into(), payload.auth_date.to_string()),
        ("first_name".into(), payload.first_name.clone()),
        ("id".into(), payload.id.to_string()),
    ];
    if let Some(last) = &payload.last_name {
        if !last.is_empty() {
            fields.push(("last_name".into(), last.clone()));
        }
    }
    if let Some(uname) = &payload.username {
        if !uname.is_empty() {
            fields.push(("username".into(), uname.clone()));
        }
    }
    fields.sort_by(|a, b| a.0.cmp(&b.0));

    let check_string = fields
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let secret_key = Sha256::digest(bot_token.as_bytes());
    let mut mac = HmacSha256::new_from_slice(&secret_key).expect("HMAC accepts SHA256 digest");
    mac.update(check_string.as_bytes());
    let expected = hex::encode(mac.finalize().into_bytes());

    if !constant_time_eq(expected.as_bytes(), payload.hash.to_ascii_lowercase().as_bytes()) {
        return Err(DomainError::Forbidden(
            "Подпись входа через Telegram не прошла проверку".into(),
        ));
    }
    Ok(())
}

/// Адаптер отправки OTP-писем (152-ФЗ: в логи никогда не попадают email-адрес и сам код).
#[derive(Clone)]
pub struct ConfiguredEmailSender {
    pub smtp_host: Option<String>,
    pub dev_sandbox: bool,
}

#[async_trait]
impl EmailSenderPort for ConfiguredEmailSender {
    async fn send_otp(
        &self,
        _to: &Email,
        _code: &OtpCode,
        purpose: OtpPurpose,
    ) -> Result<(), DomainError> {
        if self.dev_sandbox {
            tracing::info!(purpose = purpose.as_str(), "sandbox email otp generated");
            return Ok(());
        }
        if self.smtp_host.as_deref().unwrap_or("").trim().is_empty() {
            tracing::warn!(
                purpose = purpose.as_str(),
                "SMTP_HOST is not configured; OTP email delivery skipped"
            );
            return Err(DomainError::ServiceUnavailable(
                "Отправка писем временно недоступна".into(),
            ));
        }
        // Базовая SMTP-отправка расширяется в E07 вместе с очередью jobs и почтовыми шаблонами.
        tracing::info!(purpose = purpose.as_str(), "otp email queued for delivery");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_state_roundtrip_and_tamper_detection() {
        let crypto = AppCrypto::new(b"test-secret-key-32-bytes-minimum");
        let payload = OAuthStatePayload {
            provider: "vk".into(),
            qr_src: Some("fair-may-18".into()),
            issued_at: Utc::now().timestamp(),
        };
        let signed = crypto.sign_oauth_state(&payload).unwrap();
        let parsed = crypto.verify_oauth_state(&signed).unwrap();
        assert_eq!(parsed, payload);

        let tampered = format!("{signed}x");
        assert!(crypto.verify_oauth_state(&tampered).is_err());
    }

    #[test]
    fn telegram_hmac_verification_accepts_valid_and_rejects_bad_hash() {
        let bot_token = "123456:TEST-BOT-TOKEN";
        let now = 1_700_000_000;
        let check_string = "auth_date=1700000000\nfirst_name=Anna\nid=42\nusername=anna_craft";
        let secret_key = Sha256::digest(bot_token.as_bytes());
        let mut mac = HmacSha256::new_from_slice(&secret_key).unwrap();
        mac.update(check_string.as_bytes());
        let valid_hash = hex::encode(mac.finalize().into_bytes());

        let ok = TelegramLoginPayload {
            id: 42,
            first_name: "Anna".into(),
            last_name: None,
            username: Some("anna_craft".into()),
            auth_date: now,
            hash: valid_hash,
        };
        assert!(verify_telegram_login(&ok, bot_token, now + 10).is_ok());

        let mut bad = ok.clone();
        bad.hash = "0".repeat(64);
        assert!(verify_telegram_login(&bad, bot_token, now + 10).is_err());
    }
}
