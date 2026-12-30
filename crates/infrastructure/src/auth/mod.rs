use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use master_platform_domain::identity::{CryptoPort, Email, EmailSenderPort, OtpCode, OtpPurpose};
use master_platform_domain::DomainError;
use rand::{Rng, RngCore};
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

    /// Генерирует криптостойкий одноразовый nonce для привязки OAuth state к браузеру.
    pub fn generate_oauth_nonce(&self) -> String {
        let mut bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut bytes);
        URL_SAFE_NO_PAD.encode(bytes)
    }

    pub fn verify_constant_time(&self, a: &str, b: &str) -> bool {
        constant_time_eq(a.as_bytes(), b.as_bytes())
    }

    /// Подписывает OAuth state (включая nonce и qr_src для устойчивости к WebView и CSRF).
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
            return Err(DomainError::Forbidden(
                "Подпись OAuth state недействительна".into(),
            ));
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| DomainError::Validation("Некорректное кодирование OAuth state".into()))?;
        let payload: OAuthStatePayload = serde_json::from_slice(&bytes)
            .map_err(|_| DomainError::Validation("Некорректное содержимое OAuth state".into()))?;
        let now = Utc::now().timestamp();
        if (now - payload.issued_at).abs() > 900 {
            return Err(DomainError::Validation(
                "Срок действия OAuth state истёк".into(),
            ));
        }
        Ok(payload)
    }

    /// Подписывает бессрочно-стойкий (90 дней) токен отписки в один клик от анонсов мастера.
    pub fn sign_unsubscribe_token(
        &self,
        master_id: uuid::Uuid,
        user_id: uuid::Uuid,
    ) -> Result<String, DomainError> {
        let payload = UnsubscribeTokenPayload {
            m: master_id,
            u: user_id,
            iat: Utc::now().timestamp(),
        };
        let json = serde_json::to_vec(&payload)
            .map_err(|_| DomainError::Internal("unsubscribe token encode failed".into()))?;
        let encoded = URL_SAFE_NO_PAD.encode(json);
        let sig = self.hash_secret(&format!("unsub:{encoded}"));
        Ok(format!("{encoded}.{sig}"))
    }

    /// Проверяет подпись и срок действия (90 дней) токена отписки от анонсов.
    pub fn verify_unsubscribe_token(
        &self,
        raw: &str,
    ) -> Result<(uuid::Uuid, uuid::Uuid), DomainError> {
        let (encoded, sig) = raw
            .split_once('.')
            .ok_or_else(|| DomainError::Validation("Некорректная ссылка отписки".into()))?;
        if !self.verify_secret_hash(&format!("unsub:{encoded}"), sig) {
            return Err(DomainError::Forbidden(
                "Подпись ссылки отписки недействительна".into(),
            ));
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| DomainError::Validation("Некорректное кодирование ссылки отписки".into()))?;
        let payload: UnsubscribeTokenPayload = serde_json::from_slice(&bytes)
            .map_err(|_| DomainError::Validation("Некорректное содержимое ссылки отписки".into()))?;
        let now = Utc::now().timestamp();
        if now - payload.iat > 90 * 86_400 || payload.iat - now > 300 {
            return Err(DomainError::Validation(
                "Срок действия ссылки отписки истёк".into(),
            ));
        }
        Ok((payload.m, payload.u))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct UnsubscribeTokenPayload {
    m: uuid::Uuid,
    u: uuid::Uuid,
    iat: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthStatePayload {
    pub provider: String,
    pub nonce: String,
    pub qr_src: Option<String>,
    pub consent_pdn: bool,
    pub consent_marketing: bool,
    pub issued_at: i64,
}

impl CryptoPort for AppCrypto {
    fn generate_session_token(&self) -> String {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn generate_otp_code(&self) -> OtpCode {
        let num: u32 = rand::thread_rng().gen_range(0..1_000_000);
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
    pub photo_url: Option<String>,
    pub auth_date: i64,
    pub hash: String,
}

/// Проверяет криптографическую подпись Telegram Login Widget по стандарту Telegram (включая photo_url).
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
    if let Some(photo) = &payload.photo_url {
        if !photo.is_empty() {
            fields.push(("photo_url".into(), photo.clone()));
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

/// Профиль пользователя, полученный от OAuth2-провайдера (VK ID / Яндекс ID).
#[derive(Debug, Clone)]
pub struct OAuthExternalProfile {
    pub provider_user_id: String,
    pub display_name: String,
    pub username: Option<String>,
    pub email: Option<Email>,
    pub email_verified: bool,
}

#[derive(Clone)]
pub struct OAuthClient {
    http: reqwest::Client,
    pub vk_client_id: Option<String>,
    pub vk_client_secret: Option<String>,
    pub yandex_client_id: Option<String>,
    pub yandex_client_secret: Option<String>,
}

impl OAuthClient {
    pub fn new(
        vk_client_id: Option<String>,
        vk_client_secret: Option<String>,
        yandex_client_id: Option<String>,
        yandex_client_secret: Option<String>,
    ) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("reqwest client"),
            vk_client_id,
            vk_client_secret,
            yandex_client_id,
            yandex_client_secret,
        }
    }

    pub async fn exchange_yandex_code(&self, code: &str) -> Result<OAuthExternalProfile, DomainError> {
        let (Some(client_id), Some(client_secret)) = (&self.yandex_client_id, &self.yandex_client_secret)
        else {
            return Err(DomainError::ServiceUnavailable(
                "Яндекс ID не настроен на сервере".into(),
            ));
        };

        #[derive(Deserialize)]
        struct YandexTokenResp {
            access_token: String,
        }
        #[derive(Deserialize)]
        struct YandexInfoResp {
            id: String,
            login: Option<String>,
            real_name: Option<String>,
            display_name: Option<String>,
            default_email: Option<String>,
        }

        let token_res: YandexTokenResp = self
            .http
            .post("https://oauth.yandex.ru/token")
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("client_id", client_id.as_str()),
                ("client_secret", client_secret.as_str()),
            ])
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Не удалось связаться с Яндекс ID".into()))?
            .error_for_status()
            .map_err(|_| DomainError::Forbidden("Яндекс ID отклонил код авторизации".into()))?
            .json()
            .await
            .map_err(|_| DomainError::Internal("yandex token parse error".into()))?;

        let info: YandexInfoResp = self
            .http
            .get("https://login.yandex.ru/info?format=json")
            .header("Authorization", format!("OAuth {}", token_res.access_token))
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Не удалось получить профиль Яндекс ID".into()))?
            .error_for_status()
            .map_err(|_| DomainError::Forbidden("Яндекс ID отклонил запрос профиля".into()))?
            .json()
            .await
            .map_err(|_| DomainError::Internal("yandex profile parse error".into()))?;

        let parsed_email = info
            .default_email
            .as_deref()
            .and_then(|s| Email::parse(s).ok());
        let name = info
            .real_name
            .or(info.display_name)
            .or_else(|| info.login.clone())
            .unwrap_or_else(|| "Пользователь Яндекс".to_string());

        Ok(OAuthExternalProfile {
            provider_user_id: info.id,
            display_name: name,
            username: info.login,
            email: parsed_email,
            email_verified: true,
        })
    }

    pub async fn exchange_vk_code(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<OAuthExternalProfile, DomainError> {
        let (Some(client_id), Some(client_secret)) = (&self.vk_client_id, &self.vk_client_secret)
        else {
            return Err(DomainError::ServiceUnavailable(
                "ВКонтакте ID не настроен на сервере".into(),
            ));
        };

        #[derive(Deserialize)]
        struct VkTokenResp {
            access_token: String,
            user_id: i64,
            email: Option<String>,
        }
        #[derive(Deserialize)]
        struct VkUserItem {
            first_name: String,
            last_name: String,
            screen_name: Option<String>,
        }
        #[derive(Deserialize)]
        struct VkUsersResp {
            response: Vec<VkUserItem>,
        }

        let token_res: VkTokenResp = self
            .http
            .post("https://oauth.vk.com/access_token")
            .form(&[
                ("client_id", client_id.as_str()),
                ("client_secret", client_secret.as_str()),
                ("redirect_uri", redirect_uri),
                ("code", code),
            ])
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Не удалось связаться с ВКонтакте ID".into()))?
            .error_for_status()
            .map_err(|_| DomainError::Forbidden("ВКонтакте ID отклонил код авторизации".into()))?
            .json()
            .await
            .map_err(|_| DomainError::Internal("vk token parse error".into()))?;

        let users_res: VkUsersResp = self
            .http
            .get("https://api.vk.com/method/users.get")
            .query(&[
                ("user_ids", token_res.user_id.to_string()),
                ("fields", "screen_name".to_string()),
                ("v", "5.199".to_string()),
                ("access_token", token_res.access_token),
            ])
            .send()
            .await
            .map_err(|_| DomainError::ServiceUnavailable("Не удалось получить профиль ВКонтакте".into()))?
            .error_for_status()
            .map_err(|_| DomainError::Forbidden("ВКонтакте API отклонил запрос профиля".into()))?
            .json()
            .await
            .map_err(|_| DomainError::Internal("vk profile parse error".into()))?;

        let (display_name, username) = match users_res.response.into_iter().next() {
            Some(u) => (format!("{} {}", u.first_name, u.last_name).trim().to_string(), u.screen_name),
            None => (format!("Пользователь VK {}", token_res.user_id), None),
        };
        let parsed_email = token_res.email.as_deref().and_then(|s| Email::parse(s).ok());

        Ok(OAuthExternalProfile {
            provider_user_id: token_res.user_id.to_string(),
            display_name,
            username,
            email: parsed_email,
            // VK OAuth email не всегда подтверждён для автосвязывания без OTP.
            email_verified: false,
        })
    }
}

/// Адаптер отправки OTP-писем по SMTP через lettre (152-ФЗ: без ПДн и кода в логах).
#[derive(Clone)]
pub struct ConfiguredEmailSender {
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_user: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
    pub dev_sandbox: bool,
}

#[async_trait]
impl EmailSenderPort for ConfiguredEmailSender {
    async fn send_otp(
        &self,
        to: &Email,
        code: &OtpCode,
        purpose: OtpPurpose,
    ) -> Result<(), DomainError> {
        if self.dev_sandbox {
            tracing::info!(purpose = purpose.as_str(), "sandbox email otp generated");
            return Ok(());
        }

        let host = self
            .smtp_host
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                tracing::warn!(purpose = purpose.as_str(), "SMTP_HOST is not configured");
                DomainError::ServiceUnavailable("Отправка писем временно недоступна".into())
            })?;

        let subject = match purpose {
            OtpPurpose::Login => "Код входа — Платформа мастеров",
            OtpPurpose::VerifyEmail => "Подтверждение почты — Платформа мастеров",
        };
        let body = format!(
            "Ваш одноразовый код: {}\n\nКод действует 10 минут. Никому не сообщайте его.\nПлатформа мастеров",
            code.as_str()
        );

        let message = Message::builder()
            .from(
                self.smtp_from
                    .parse()
                    .map_err(|_| DomainError::Internal("invalid SMTP_FROM address".into()))?,
            )
            .to(to
                .as_str()
                .parse()
                .map_err(|_| DomainError::Validation("Некорректный адрес получателя".into()))?)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|_| DomainError::Internal("failed to build otp email".into()))?;

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(|_| DomainError::ServiceUnavailable("Ошибка настройки SMTP-релея".into()))?
            .port(self.smtp_port);

        if let (Some(user), Some(pass)) = (&self.smtp_user, &self.smtp_password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }

        let mailer = builder.build();
        mailer.send(message).await.map_err(|_| {
            tracing::error!(purpose = purpose.as_str(), "smtp transport send failed");
            DomainError::ServiceUnavailable("Не удалось отправить письмо с кодом".into())
        })?;

        tracing::info!(purpose = purpose.as_str(), "otp email sent via smtp");
        Ok(())
    }
}

impl ConfiguredEmailSender {
    /// Отправляет письмо-уведомление (анонс мастера) с заголовками RFC 8058 One-Click List-Unsubscribe (152-ФЗ: без ПДн в логах).
    pub async fn send_announcement_email(
        &self,
        to_email: &str,
        master_name: &str,
        title: &str,
        body: &str,
        unsubscribe_url: &str,
    ) -> Result<(), String> {
        if self.dev_sandbox {
            tracing::info!("sandbox announcement email dispatched");
            return Ok(());
        }

        let host = self
            .smtp_host
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "SMTP_NOT_CONFIGURED".to_string())?;

        let subject = format!("{master_name}: {title}");
        let text = format!(
            "{title}\n\n{body}\n\n---\nВы получили этот анонс от мастера «{master_name}».\nОтписаться в один клик: {unsubscribe_url}\n"
        );

        let message = Message::builder()
            .from(
                self.smtp_from
                    .parse()
                    .map_err(|_| "SMTP_FROM_INVALID".to_string())?,
            )
            .to(to_email
                .parse()
                .map_err(|_| "RECIPIENT_INVALID".to_string())?)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .header(ListUnsubscribeHeader(format!("<{unsubscribe_url}>")))
            .header(ListUnsubscribePostHeader)
            .body(text)
            .map_err(|_| "EMAIL_BUILD_ERROR".to_string())?;

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(|_| "SMTP_RELAY_ERROR".to_string())?
            .port(self.smtp_port);

        if let (Some(user), Some(pass)) = (&self.smtp_user, &self.smtp_password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }

        builder
            .build()
            .send(message)
            .await
            .map_err(|_| "SMTP_SEND_ERROR".to_string())?;

        Ok(())
    }
}

#[derive(Clone)]
struct ListUnsubscribeHeader(String);

impl lettre::message::header::Header for ListUnsubscribeHeader {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe")
    }

    fn parse(s: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self(s.to_string()))
    }

    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(Self::name(), self.0.clone())
    }
}

#[derive(Clone)]
struct ListUnsubscribePostHeader;

impl lettre::message::header::Header for ListUnsubscribePostHeader {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe-Post")
    }

    fn parse(_s: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self)
    }

    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(
            Self::name(),
            "List-Unsubscribe=One-Click".to_string(),
        )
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
            nonce: crypto.generate_oauth_nonce(),
            qr_src: Some("fair-may-18".into()),
            consent_pdn: true,
            consent_marketing: false,
            issued_at: Utc::now().timestamp(),
        };
        let signed = crypto.sign_oauth_state(&payload).unwrap();
        let parsed = crypto.verify_oauth_state(&signed).unwrap();
        assert_eq!(parsed, payload);

        let tampered = format!("{signed}x");
        assert!(crypto.verify_oauth_state(&tampered).is_err());
    }

    #[test]
    fn telegram_hmac_verification_supports_photo_url_and_rejects_bad_hash() {
        let bot_token = "123456:TEST-BOT-TOKEN";
        let now = 1_700_000_000;
        let check_string = "auth_date=1700000000\nfirst_name=Anna\nid=42\nphoto_url=https://t.me/i/userpic/1.jpg\nusername=anna_craft";
        let secret_key = Sha256::digest(bot_token.as_bytes());
        let mut mac = HmacSha256::new_from_slice(&secret_key).unwrap();
        mac.update(check_string.as_bytes());
        let valid_hash = hex::encode(mac.finalize().into_bytes());

        let ok = TelegramLoginPayload {
            id: 42,
            first_name: "Anna".into(),
            last_name: None,
            username: Some("anna_craft".into()),
            photo_url: Some("https://t.me/i/userpic/1.jpg".into()),
            auth_date: now,
            hash: valid_hash,
        };
        assert!(verify_telegram_login(&ok, bot_token, now + 10).is_ok());

        let mut bad = ok.clone();
        bad.hash = "0".repeat(64);
        assert!(verify_telegram_login(&bad, bot_token, now + 10).is_err());
    }
}
