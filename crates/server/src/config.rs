use std::fmt;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct AppConfig {
    pub bind_addr: SocketAddr,
    pub public_url: String,
    pub database_url: Option<String>,
    pub app_secret_key: String,
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_user: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
    pub vk_client_id: Option<String>,
    pub vk_client_secret: Option<String>,
    pub vk_bot_token: Option<String>,
    pub vk_group_handle: String,
    pub vk_webhook_secret: Option<String>,
    pub yandex_client_id: Option<String>,
    pub yandex_client_secret: Option<String>,
    pub telegram_bot_token: Option<String>,
    pub telegram_bot_username: String,
    pub telegram_webhook_secret: Option<String>,
    pub max_bot_token: Option<String>,
    pub max_bot_handle: String,
    pub max_webhook_secret: Option<String>,
    pub vapid_public_key: Option<String>,
    pub vapid_private_key: Option<String>,
    pub s3_endpoint: Option<String>,
    pub s3_bucket: Option<String>,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub s3_public_base_url: Option<String>,
    pub social_s3_endpoint: Option<String>,
    pub social_s3_bucket: Option<String>,
    pub social_s3_region: String,
    pub social_s3_access_key: Option<String>,
    pub social_s3_secret_key: Option<String>,
    pub social_s3_public_base_url: Option<String>,
    pub instagram_client_id: Option<String>,
    pub instagram_client_secret: Option<String>,
    pub dev_sandbox: bool,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("bind_addr", &self.bind_addr)
            .field("public_url", &self.public_url)
            .field("database_configured", &self.database_url.is_some())
            .field("secret_configured", &!self.app_secret_key.is_empty())
            .field("smtp_configured", &self.smtp_host.is_some())
            .field("vk_configured", &self.vk_client_id.is_some())
            .field("yandex_configured", &self.yandex_client_id.is_some())
            .field("telegram_configured", &self.telegram_bot_token.is_some())
            .field("max_configured", &self.max_bot_token.is_some())
            .field("vapid_configured", &self.vapid_public_key.is_some())
            .field("s3_configured", &self.s3_endpoint.is_some())
            .field("social_s3_configured", &self.social_s3_endpoint.is_some())
            .field("instagram_oauth_configured", &self.instagram_client_id.is_some())
            .field("dev_sandbox", &self.dev_sandbox)
            .finish()
    }
}

fn opt_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl AppConfig {
    pub fn from_env() -> Self {
        let bind_raw = opt_env("APP_BIND_ADDR").unwrap_or_else(|| "127.0.0.1:8085".to_string());
        let bind_addr: SocketAddr = bind_raw
            .parse()
            .expect("APP_BIND_ADDR must be a valid host:port socket address");

        let public_url = opt_env("APP_PUBLIC_URL").unwrap_or_else(|| {
            "https://xn--80aao0aweh.xn----8sbecnpeek0bbdaogk9aw0b.xn--p1ai".to_string()
        });

        let database_url = opt_env("DATABASE_URL");
        let dev_sandbox = matches!(
            std::env::var("DEV_SANDBOX").ok().as_deref(),
            Some("1") | Some("true")
        );

        let app_secret_key = opt_env("APP_SECRET_KEY")
            .or_else(|| opt_env("SESSION_SECRET"))
            .unwrap_or_else(|| {
                if dev_sandbox {
                    "dev-sandbox-secret-key-not-for-production-use".to_string()
                } else {
                    panic!("APP_SECRET_KEY is required when DEV_SANDBOX=0");
                }
            });
        if !dev_sandbox {
            let lower = app_secret_key.to_ascii_lowercase();
            if app_secret_key.len() < 32
                || lower.starts_with("replace_with")
                || lower.contains("change_me")
                || lower.contains("dev-sandbox")
            {
                panic!(
                    "APP_SECRET_KEY must be a non-placeholder secret of at least 32 characters when DEV_SANDBOX=0"
                );
            }
        }

        let smtp_port = opt_env("SMTP_PORT")
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(587);
        let smtp_from = opt_env("SMTP_FROM")
            .unwrap_or_else(|| "no-reply@xn----8sbecnpeek0bbdaogk9aw0b.xn--p1ai".to_string());

        Self {
            bind_addr,
            public_url,
            database_url,
            app_secret_key,
            smtp_host: opt_env("SMTP_HOST"),
            smtp_port,
            smtp_user: opt_env("SMTP_USER"),
            smtp_password: opt_env("SMTP_PASSWORD"),
            smtp_from,
            vk_client_id: opt_env("VK_CLIENT_ID"),
            vk_client_secret: opt_env("VK_CLIENT_SECRET"),
            vk_bot_token: opt_env("VK_BOT_TOKEN"),
            vk_group_handle: opt_env("VK_GROUP_HANDLE")
                .unwrap_or_else(|| "master_platform".to_string()),
            vk_webhook_secret: opt_env("VK_WEBHOOK_SECRET"),
            yandex_client_id: opt_env("YANDEX_CLIENT_ID"),
            yandex_client_secret: opt_env("YANDEX_CLIENT_SECRET"),
            telegram_bot_token: opt_env("TELEGRAM_BOT_TOKEN"),
            telegram_bot_username: opt_env("TELEGRAM_BOT_USERNAME")
                .unwrap_or_else(|| "master_platform_bot".to_string()),
            telegram_webhook_secret: opt_env("TELEGRAM_WEBHOOK_SECRET"),
            max_bot_token: opt_env("MAX_BOT_TOKEN"),
            max_bot_handle: opt_env("MAX_BOT_HANDLE")
                .unwrap_or_else(|| "master_platform_bot".to_string()),
            max_webhook_secret: opt_env("MAX_WEBHOOK_SECRET"),
            vapid_public_key: opt_env("VAPID_PUBLIC_KEY"),
            vapid_private_key: opt_env("VAPID_PRIVATE_KEY"),
            s3_endpoint: opt_env("S3_ENDPOINT"),
            s3_bucket: opt_env("S3_BUCKET"),
            s3_access_key: opt_env("S3_ACCESS_KEY"),
            s3_secret_key: opt_env("S3_SECRET_KEY"),
            s3_public_base_url: opt_env("S3_PUBLIC_BASE_URL"),
            social_s3_endpoint: opt_env("SOCIAL_S3_ENDPOINT"),
            social_s3_bucket: opt_env("SOCIAL_S3_BUCKET"),
            social_s3_region: opt_env("SOCIAL_S3_REGION").unwrap_or_else(|| "auto".to_string()),
            social_s3_access_key: opt_env("SOCIAL_S3_ACCESS_KEY"),
            social_s3_secret_key: opt_env("SOCIAL_S3_SECRET_KEY"),
            social_s3_public_base_url: opt_env("SOCIAL_S3_PUBLIC_BASE_URL"),
            instagram_client_id: opt_env("INSTAGRAM_CLIENT_ID"),
            instagram_client_secret: opt_env("INSTAGRAM_CLIENT_SECRET"),
            dev_sandbox,
        }
    }
}
