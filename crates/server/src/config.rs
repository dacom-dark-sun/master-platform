use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: SocketAddr,
    pub public_url: String,
    pub database_url: Option<String>,
    pub dev_sandbox: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let bind_raw =
            std::env::var("APP_BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8085".to_string());
        let bind_addr: SocketAddr = bind_raw
            .parse()
            .expect("APP_BIND_ADDR must be a valid host:port socket address");

        let public_url = std::env::var("APP_PUBLIC_URL")
            .unwrap_or_else(|_| "https://xn--80aao0aweh.xn----8sbecnpeek0bbdaogk9aw0b.xn--p1ai".to_string());

        let database_url = std::env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let dev_sandbox = matches!(
            std::env::var("DEV_SANDBOX").ok().as_deref(),
            Some("1") | Some("true")
        );

        Self {
            bind_addr,
            public_url,
            database_url,
            dev_sandbox,
        }
    }
}
