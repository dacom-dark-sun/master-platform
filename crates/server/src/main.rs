use master_platform_application::health::CheckHealth;
use master_platform_application::identity::IdentityService;
use master_platform_domain::ports::HealthCheckPort;
use master_platform_infrastructure::auth::{AppCrypto, ConfiguredEmailSender, OAuthClient};
use master_platform_infrastructure::postgres::identity::PgIdentityRepo;
use master_platform_infrastructure::postgres::{
    connect_pool, run_migrations, NoopHealthChecker, PgHealthChecker,
};
use master_platform_server::config::AppConfig;
use master_platform_server::http::{build_router, AppState};
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,master_platform_server=info")),
        )
        .init();

    let cfg = AppConfig::from_env();
    let crypto = Arc::new(AppCrypto::new(cfg.app_secret_key.as_bytes().to_vec()));
    let oauth = Arc::new(OAuthClient::new(
        cfg.vk_client_id.clone(),
        cfg.vk_client_secret.clone(),
        cfg.yandex_client_id.clone(),
        cfg.yandex_client_secret.clone(),
    ));
    let email_sender = Arc::new(ConfiguredEmailSender {
        smtp_host: cfg.smtp_host.clone(),
        smtp_port: cfg.smtp_port,
        smtp_user: cfg.smtp_user.clone(),
        smtp_password: cfg.smtp_password.clone(),
        smtp_from: cfg.smtp_from.clone(),
        dev_sandbox: cfg.dev_sandbox,
    });

    let (health_port, identity_svc): (Arc<dyn HealthCheckPort>, Option<Arc<IdentityService>>) =
        match &cfg.database_url {
            Some(url) => {
                let pool = connect_pool(url)
                    .await
                    .expect("failed to connect to PostgreSQL");
                run_migrations(&pool)
                    .await
                    .expect("failed to execute embedded sqlx migrations");
                tracing::info!("PostgreSQL connected and migrations applied");

                let identity_repo = Arc::new(PgIdentityRepo::new(pool.clone()));
                let identity = Arc::new(IdentityService::new(
                    identity_repo,
                    email_sender,
                    crypto.clone(),
                    cfg.dev_sandbox,
                ));
                (Arc::new(PgHealthChecker::new(pool)), Some(identity))
            }
            None => {
                if !cfg.dev_sandbox {
                    panic!("DATABASE_URL is required when DEV_SANDBOX=0");
                }
                tracing::warn!("DATABASE_URL is not set; starting in DEV_SANDBOX smoke mode");
                (Arc::new(NoopHealthChecker), None)
            }
        };

    let state = AppState {
        check_health: Arc::new(CheckHealth::new(health_port, cfg.dev_sandbox)),
        identity: identity_svc,
        master_lookup: None,
        crypto,
        oauth,
        public_url: cfg.public_url.clone(),
        telegram_bot_token: cfg.telegram_bot_token.clone(),
        dev_sandbox: cfg.dev_sandbox,
    };

    let router = build_router(state);
    let listener = tokio::net::TcpListener::bind(cfg.bind_addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!(bind = %cfg.bind_addr, "master-platform-server listening");

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("HTTP server terminated unexpectedly");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("graceful shutdown initiated");
}
