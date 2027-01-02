use master_platform_application::crm::CrmService;
use master_platform_application::health::CheckHealth;
use master_platform_application::identity::IdentityService;
use master_platform_application::messaging::{BotHandles, MessagingService};
use master_platform_application::operator::OperatorService;
use master_platform_application::orders::OrderService;
use master_platform_application::qr::QrService;
use master_platform_application::showcase::ShowcaseService;
use master_platform_application::social::SocialService;
use master_platform_domain::ports::{HealthCheckPort, MasterLookupPort};
use master_platform_infrastructure::auth::{AppCrypto, ConfiguredEmailSender, OAuthClient};
use master_platform_infrastructure::export::crm_exporter::NativeCrmExporter;
use master_platform_infrastructure::export::qr_renderer::NativeQrRenderer;
use master_platform_infrastructure::notify::MultiChannelDispatcher;
use master_platform_infrastructure::postgres::crm::PgCrmRepo;
use master_platform_infrastructure::postgres::identity::PgIdentityRepo;
use master_platform_infrastructure::postgres::messaging::PgMessagingRepo;
use master_platform_infrastructure::postgres::operator::PgOperatorRepo;
use master_platform_infrastructure::postgres::orders::PgOrderRepo;
use master_platform_infrastructure::postgres::qr::PgQrRepo;
use master_platform_infrastructure::postgres::showcase::PgShowcaseRepo;
use master_platform_infrastructure::postgres::social::PgSocialRepo;
use master_platform_infrastructure::postgres::{
    connect_pool, run_migrations, NoopHealthChecker, PgHealthChecker,
};
use master_platform_infrastructure::realtime::PgRealtimeEventBus;
use master_platform_infrastructure::s3::social_buffer::{SocialBufferStorage, SocialS3Config};
use master_platform_infrastructure::s3::{HybridMediaStorage, NativeImageProcessor, S3Config};
use master_platform_infrastructure::social::cipher::AesGcmTokenCipher;
use master_platform_infrastructure::social::NativeSocialPublisher;
use master_platform_server::config::AppConfig;
use master_platform_server::http::{build_router, AppState};
use master_platform_server::workers::jobs_worker::run_jobs_worker;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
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
    let s3_cfg = match (
        &cfg.s3_endpoint,
        &cfg.s3_bucket,
        &cfg.s3_access_key,
        &cfg.s3_secret_key,
    ) {
        (Some(endpoint), Some(bucket), Some(access_key), Some(secret_key)) => Some(S3Config {
            endpoint: endpoint.clone(),
            bucket: bucket.clone(),
            access_key: access_key.clone(),
            secret_key: secret_key.clone(),
            public_base_url: cfg
                .s3_public_base_url
                .clone()
                .unwrap_or_else(|| format!("{}/{}", endpoint.trim_end_matches('/'), bucket)),
        }),
        _ => None,
    };

    let social_s3_cfg = match (
        &cfg.social_s3_endpoint,
        &cfg.social_s3_bucket,
        &cfg.social_s3_access_key,
        &cfg.social_s3_secret_key,
    ) {
        (Some(endpoint), Some(bucket), Some(access_key), Some(secret_key)) => {
            Some(SocialS3Config {
                endpoint: endpoint.clone(),
                bucket: bucket.clone(),
                region: cfg.social_s3_region.clone(),
                access_key: access_key.clone(),
                secret_key: secret_key.clone(),
                public_base_url: cfg
                    .social_s3_public_base_url
                    .clone()
                    .unwrap_or_else(|| format!("{}/{}", endpoint.trim_end_matches('/'), bucket)),
            })
        }
        _ => None,
    };

    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let (
        health_port,
        identity_svc,
        showcase_svc,
        qr_svc,
        orders_svc,
        crm_svc,
        messaging_svc,
        operator_svc,
        social_svc,
        realtime_bus,
        master_lookup,
    ): (
        Arc<dyn HealthCheckPort>,
        Option<Arc<IdentityService>>,
        Option<Arc<ShowcaseService>>,
        Option<Arc<QrService>>,
        Option<Arc<OrderService>>,
        Option<Arc<CrmService>>,
        Option<Arc<MessagingService>>,
        Option<Arc<OperatorService>>,
        Option<Arc<SocialService>>,
        Option<Arc<PgRealtimeEventBus>>,
        Option<Arc<dyn MasterLookupPort>>,
    ) = match &cfg.database_url {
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
                email_sender.clone(),
                crypto.clone(),
                cfg.dev_sandbox,
            ));

            let showcase_repo = Arc::new(PgShowcaseRepo::new(pool.clone()));
            let image_processor = Arc::new(NativeImageProcessor);
            let media_storage = Arc::new(HybridMediaStorage::new(pool.clone(), s3_cfg));
            let showcase = Arc::new(ShowcaseService::new(
                showcase_repo.clone(),
                image_processor,
                media_storage.clone(),
            ));

            let qr_repo = Arc::new(PgQrRepo::new(pool.clone()));
            let qr = Arc::new(QrService::new(qr_repo, Arc::new(NativeQrRenderer)));

            let realtime = Arc::new(PgRealtimeEventBus::new(pool.clone()));
            let order_repo = Arc::new(PgOrderRepo::new(pool.clone()));
            let orders = Arc::new(OrderService::new(
                order_repo,
                showcase_repo.clone(),
                realtime.clone(),
            ));
            let crm = Arc::new(CrmService::new(
                Arc::new(PgCrmRepo::new(pool.clone())),
                Arc::new(NativeCrmExporter),
                realtime.clone(),
            ));

            let dispatcher = Arc::new(MultiChannelDispatcher::new(
                email_sender.clone(),
                cfg.telegram_bot_token.clone(),
                cfg.vk_bot_token.clone(),
                cfg.max_bot_token.clone(),
                cfg.vapid_public_key.clone(),
                cfg.vapid_private_key.clone(),
                format!("mailto:{}", cfg.smtp_from),
                cfg.dev_sandbox,
            ));
            let unsub_sign_crypto = crypto.clone();
            let unsub_verify_crypto = crypto.clone();
            let messaging = Arc::new(MessagingService::new(
                Arc::new(PgMessagingRepo::new(pool.clone())),
                dispatcher,
                crypto.clone(),
                realtime.clone(),
                BotHandles {
                    telegram_username: cfg.telegram_bot_username.clone(),
                    vk_group_handle: cfg.vk_group_handle.clone(),
                    max_bot_handle: cfg.max_bot_handle.clone(),
                    public_url: cfg.public_url.clone(),
                    dev_sandbox: cfg.dev_sandbox,
                },
                Arc::new(move |master_id, user_id| {
                    unsub_sign_crypto.sign_unsubscribe_token(master_id.0, user_id.0)
                }),
                Arc::new(move |raw| {
                    unsub_verify_crypto
                        .verify_unsubscribe_token(raw)
                        .map(|(m, u)| (master_platform_domain::MasterId(m), master_platform_domain::UserId(u)))
                }),
            ));

            let operator = Arc::new(OperatorService::new(
                Arc::new(PgOperatorRepo::new(pool.clone())),
                crypto.clone(),
                media_storage,
            ));

            let social_storage = Arc::new(SocialBufferStorage::new(
                pool.clone(),
                social_s3_cfg,
                cfg.public_url.clone(),
            ));
            let social_publisher = Arc::new(NativeSocialPublisher::new(
                cfg.telegram_bot_token.clone(),
                cfg.vk_client_id.clone(),
                cfg.instagram_client_id.clone(),
                cfg.instagram_client_secret.clone(),
                cfg.dev_sandbox,
            ));
            let social_cipher = Arc::new(AesGcmTokenCipher::from_secret(&cfg.app_secret_key));
            let social = Arc::new(SocialService::new(
                Arc::new(PgSocialRepo::new(pool.clone())),
                social_storage,
                social_publisher,
                social_cipher,
                messaging.clone(),
            ));

            // Фоновый воркер очереди jobs (FOR UPDATE SKIP LOCKED): доставка, кросспостинг и 152-ФЗ purge_media.
            let worker_messaging = messaging.clone();
            let worker_operator = operator.clone();
            let worker_social = social.clone();
            let worker_shutdown = shutdown_rx.clone();
            tokio::spawn(async move {
                run_jobs_worker(
                    worker_messaging,
                    worker_operator,
                    worker_social,
                    worker_shutdown,
                )
                .await;
            });

            // Периодическая очистка SSE-буфера старше 24 часов.
            let prune_bus = realtime.clone();
            let mut prune_shutdown = shutdown_rx.clone();
            tokio::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(3600));
                loop {
                    tokio::select! {
                        _ = prune_shutdown.changed() => {
                            if *prune_shutdown.borrow() {
                                break;
                            }
                        }
                        _ = ticker.tick() => {
                            prune_bus.prune_older_than_24h().await;
                        }
                    }
                }
            });

            (
                Arc::new(PgHealthChecker::new(pool)),
                Some(identity),
                Some(showcase),
                Some(qr),
                Some(orders),
                Some(crm),
                Some(messaging),
                Some(operator),
                Some(social),
                Some(realtime),
                Some(showcase_repo),
            )
        }
        None => {
            if !cfg.dev_sandbox {
                panic!("DATABASE_URL is required when DEV_SANDBOX=0");
            }
            tracing::warn!("DATABASE_URL is not set; starting in DEV_SANDBOX smoke mode");
            (
                Arc::new(NoopHealthChecker),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
        }
    };

    let state = AppState {
        check_health: Arc::new(CheckHealth::new(health_port, cfg.dev_sandbox)),
        identity: identity_svc,
        showcase: showcase_svc,
        qr: qr_svc,
        orders: orders_svc,
        crm: crm_svc,
        messaging: messaging_svc,
        operator: operator_svc,
        social: social_svc,
        realtime: realtime_bus,
        master_lookup,
        crypto,
        oauth,
        public_url: cfg.public_url.clone(),
        telegram_bot_token: cfg.telegram_bot_token.clone(),
        telegram_webhook_secret: cfg.telegram_webhook_secret.clone(),
        vk_webhook_secret: cfg.vk_webhook_secret.clone(),
        max_webhook_secret: cfg.max_webhook_secret.clone(),
        vapid_public_key: cfg.vapid_public_key.clone(),
        social_s3_csp_origins: [
            cfg.social_s3_endpoint.clone(),
            cfg.social_s3_public_base_url.clone(),
        ]
        .into_iter()
        .flatten()
        .collect(),
        dev_sandbox: cfg.dev_sandbox,
    };

    let router = build_router(state);
    let listener = tokio::net::TcpListener::bind(cfg.bind_addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!(bind = %cfg.bind_addr, "master-platform-server listening");

    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = shutdown_tx.send(true);
        })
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
