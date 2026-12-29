use std::fmt;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct AppConfig {
    pub bind_addr: SocketAddr,
    pub public_url: String,
    pub database_url: Option<String>,
    pub app_secret_key: String,
    pub smtp_host: Option<String>,
    pub vk_client_id: Option<String>,
    pub yandex_client_id: Option<String>,
    pub telegram_bot_token: Option<String>,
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

        Self {
            bind_addr,
            public_url,
            database_url,
            app_secret_key,
            smtp_host: opt_env("SMTP_HOST"),
            vk_client_id: opt_env("VK_CLIENT_ID"),
            yandex_client_id: opt_env("YANDEX_CLIENT_ID"),
            telegram_bot_token: opt_env("TELEGRAM_BOT_TOKEN"),
            dev_sandbox,
        }
    }
}
