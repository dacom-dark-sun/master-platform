use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use master_platform_application::crm::CrmService;
use master_platform_application::health::CheckHealth;
use master_platform_application::identity::IdentityService;
use master_platform_application::messaging::{BotHandles, MessagingService};
use master_platform_application::operator::OperatorService;
use master_platform_application::orders::OrderService;
use master_platform_application::qr::QrService;
use master_platform_application::showcase::ShowcaseService;
use master_platform_application::social::SocialService;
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
use master_platform_infrastructure::postgres::NoopHealthChecker;
use master_platform_infrastructure::realtime::PgRealtimeEventBus;
use master_platform_infrastructure::s3::social_buffer::SocialBufferStorage;
use master_platform_infrastructure::s3::{HybridMediaStorage, NativeImageProcessor};
use master_platform_infrastructure::social::cipher::AesGcmTokenCipher;
use master_platform_infrastructure::social::NativeSocialPublisher;
use master_platform_server::http::{build_router, AppState};
use std::sync::Arc;
use tower::ServiceExt;

fn test_router(dev_sandbox: bool) -> axum::Router {
    let state = AppState {
        check_health: Arc::new(CheckHealth::new(Arc::new(NoopHealthChecker), dev_sandbox)),
        identity: None,
        showcase: None,
        qr: None,
        orders: None,
        crm: None,
        messaging: None,
        operator: None,
        social: None,
        realtime: None,
        master_lookup: None,
        crypto: Arc::new(AppCrypto::new(b"test-secret-key-for-smoke".to_vec())),
        oauth: Arc::new(OAuthClient::new(None, None, None, None)),
        public_url: "https://example.test".to_string(),
        telegram_bot_token: None,
        telegram_webhook_secret: None,
        vk_webhook_secret: None,
        max_webhook_secret: None,
        vapid_public_key: None,
        social_s3_csp_origins: Vec::new(),
        dev_sandbox,
    };
    build_router(state)
}

#[tokio::test]
async fn healthz_returns_ok_json_in_sandbox_and_503_in_prod_without_db() {
    let app = test_router(true);
    let res = app
        .oneshot(Request::builder().uri("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert_eq!(res.headers()["x-frame-options"], "DENY");
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["database"], "not_configured");

    let prod_app = test_router(false);
    let res = prod_app
        .oneshot(Request::builder().uri("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn unknown_api_route_returns_404_json_error() {
    let app = test_router(true);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn openapi_endpoint_returns_valid_spec() {
    let app = test_router(true);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(json["paths"]["/healthz"].is_object());
    assert!(json["paths"]["/api/v1/auth/email/request-otp"].is_object());
}

#[tokio::test]
async fn metrics_endpoint_returns_prometheus_text() {
    let app = test_router(true);
    let res = app
        .oneshot(Request::builder().uri("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("master_platform_up 1"));
}

#[tokio::test]
async fn public_storefront_route_injects_og_meta() {
    let app = test_router(true);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/@anna-ceramics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(body.to_vec()).unwrap();
    assert!(html.contains("@anna-ceramics"));
    assert!(html.contains("og:title"));
    assert!(html.contains("noindex, nofollow"));
}

#[tokio::test]
async fn postgres_e02_identity_otp_consents_and_session_flow() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let pool = master_platform_infrastructure::postgres::connect_pool(&database_url)
        .await
        .expect("connect_pool should succeed against CI PostgreSQL");
    master_platform_infrastructure::postgres::run_migrations(&pool)
        .await
        .expect("run_migrations should succeed");
    master_platform_infrastructure::postgres::run_migrations(&pool)
        .await
        .expect("repeated run_migrations should be idempotent");

    let crypto = Arc::new(AppCrypto::new(b"ci-integration-secret-key".to_vec()));
    let email_sender = Arc::new(ConfiguredEmailSender {
        smtp_host: None,
        smtp_port: 587,
        smtp_user: None,
        smtp_password: None,
        smtp_from: "no-reply@example.test".to_string(),
        dev_sandbox: true,
    });
    let identity_repo = Arc::new(PgIdentityRepo::new(pool.clone()));
    let identity = Arc::new(IdentityService::new(
        identity_repo,
        email_sender.clone(),
        crypto.clone(),
        true,
    ));

    let showcase_repo = Arc::new(PgShowcaseRepo::new(pool.clone()));
    let media_storage = Arc::new(HybridMediaStorage::new(pool.clone(), None));
    let showcase = Arc::new(ShowcaseService::new(
        showcase_repo.clone(),
        Arc::new(NativeImageProcessor),
        media_storage.clone(),
    ));
    let qr = Arc::new(QrService::new(
        Arc::new(PgQrRepo::new(pool.clone())),
        Arc::new(NativeQrRenderer),
    ));
    let realtime = Arc::new(PgRealtimeEventBus::new(pool.clone()));
    let orders = Arc::new(OrderService::new(
        Arc::new(PgOrderRepo::new(pool.clone())),
        showcase_repo.clone(),
        realtime.clone(),
    ));
    let crm = Arc::new(CrmService::new(
        Arc::new(PgCrmRepo::new(pool.clone())),
        Arc::new(NativeCrmExporter),
        realtime.clone(),
    ));
    let dispatcher = Arc::new(MultiChannelDispatcher::new(
        email_sender,
        None,
        None,
        None,
        None,
        None,
        "mailto:no-reply@example.test".to_string(),
        true,
    ));
    let unsub_sign_crypto = crypto.clone();
    let unsub_verify_crypto = crypto.clone();
    let messaging = Arc::new(MessagingService::new(
        Arc::new(PgMessagingRepo::new(pool.clone())),
        dispatcher,
        crypto.clone(),
        realtime.clone(),
        BotHandles {
            telegram_username: "master_platform_test_bot".to_string(),
            vk_group_handle: "master_platform_test".to_string(),
            max_bot_handle: "master_platform_test_bot".to_string(),
            public_url: "http://127.0.0.1:8085".to_string(),
            dev_sandbox: true,
        },
        Arc::new(move |master_id, user_id| {
            unsub_sign_crypto.sign_unsubscribe_token(master_id.0, user_id.0)
        }),
        Arc::new(move |raw| {
            unsub_verify_crypto.verify_unsubscribe_token(raw).map(|(m, u)| {
                (
                    master_platform_domain::MasterId(m),
                    master_platform_domain::UserId(u),
                )
            })
        }),
    ));

    let operator = Arc::new(OperatorService::new(
        Arc::new(PgOperatorRepo::new(pool.clone())),
        crypto.clone(),
        media_storage,
    ));
    let social = Arc::new(SocialService::new(
        Arc::new(PgSocialRepo::new(pool.clone())),
        Arc::new(SocialBufferStorage::new(
            pool.clone(),
            None,
            "http://127.0.0.1:8085".to_string(),
        )),
        Arc::new(NativeSocialPublisher::new(None, None, None, None, true)),
        Arc::new(AesGcmTokenCipher::from_secret("test-secret-key-for-smoke-32bytes")),
        messaging.clone(),
    ));

    let state = AppState {
        check_health: Arc::new(CheckHealth::new(
            Arc::new(master_platform_infrastructure::postgres::PgHealthChecker::new(pool.clone())),
            false,
        )),
        identity: Some(identity),
        showcase: Some(showcase),
        qr: Some(qr),
        orders: Some(orders),
        crm: Some(crm),
        messaging: Some(messaging.clone()),
        operator: Some(operator),
        social: Some(social.clone()),
        realtime: Some(realtime),
        master_lookup: Some(showcase_repo),
        crypto: crypto.clone(),
        oauth: Arc::new(OAuthClient::new(None, None, None, None)),
        public_url: "http://127.0.0.1:8085".to_string(),
        telegram_bot_token: None,
        telegram_webhook_secret: Some("test-tg-webhook-secret".to_string()),
        vk_webhook_secret: Some("test-vk-webhook-secret".to_string()),
        max_webhook_secret: Some("test-max-webhook-secret".to_string()),
        vapid_public_key: Some("test-vapid-public-key".to_string()),
        social_s3_csp_origins: Vec::new(),
        dev_sandbox: true,
    };
    let app = build_router(state);

    // 1. Запрос /api/v1/auth/me без cookie -> 401 UNAUTHORIZED
    let unauth = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/auth/me").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Запрос Email OTP (уникальный email для повторяемости тестов)
    let email = format!("master-{}@example.ru", uuid::Uuid::now_v7());
    let req_otp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/email/request-otp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "email": email, "purpose": "login" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(req_otp.status(), StatusCode::OK);
    let otp_body: serde_json::Value =
        serde_json::from_slice(&req_otp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let code = otp_body["sandbox_code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 6);

    // 3. Проверка OTP без согласия 152-ФЗ -> 422 VALIDATION_ERROR
    let no_consent = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/email/verify-otp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": email,
                        "code": code,
                        "display_name": "Анна Керамика",
                        "consent_pdn": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_consent.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Новый OTP и вход с согласием 152-ФЗ -> 200 OK + Set-Cookie mp_session
    let req_otp2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/email/request-otp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "email": email, "purpose": "login" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let otp_body2: serde_json::Value =
        serde_json::from_slice(&req_otp2.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let code2 = otp_body2["sandbox_code"].as_str().unwrap().to_string();

    let verify_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/email/verify-otp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": email,
                        "code": code2,
                        "display_name": "Анна Керамика",
                        "consent_pdn": true,
                        "consent_marketing": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_ok.status(), StatusCode::OK);
    let set_cookie = verify_ok
        .headers()
        .get(header::SET_COOKIE)
        .expect("Set-Cookie mp_session expected")
        .to_str()
        .unwrap()
        .to_string();
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
    assert!(cookie_pair.starts_with("mp_session="));

    // 5. GET /api/v1/auth/me с cookie -> 200 OK + consents (2 записи)
    let me_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);
    let me_json: serde_json::Value =
        serde_json::from_slice(&me_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(me_json["user"]["display_name"], "Анна Керамика");
    assert_eq!(me_json["user"]["email_verified"], true);
    assert_eq!(me_json["consents"].as_array().unwrap().len(), 2);

    // 6. POST /api/v1/auth/logout -> 204 NO_CONTENT, повторный /me -> 401
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/logout")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::NO_CONTENT);

    let after_logout = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);

    // 7. Проверка per-email rate-limit (5 OTP за 10 минут -> 6-й даёт 429 RATE_LIMITED)
    let rl_email = format!("rl-{}@example.ru", uuid::Uuid::now_v7());
    for _ in 0..5 {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/email/request-otp")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::json!({ "email": rl_email, "purpose": "login" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let sixth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/email/request-otp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "email": rl_email, "purpose": "login" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sixth.status(), StatusCode::TOO_MANY_REQUESTS);

    // 8. Проверка OAuth state + HttpOnly nonce cookie (без cookie callback возвращает 403)
    let start_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/oauth/vk/start?qr_src=fair_18&consent_pdn=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_res.status(), StatusCode::OK);
    let has_nonce_cookie = start_res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|h| h.to_str().unwrap_or("").starts_with("mp_oauth_nonce="));
    assert!(has_nonce_cookie, "oauth_start must set mp_oauth_nonce cookie");
    let start_body = start_res.into_body().collect().await.unwrap().to_bytes();
    let start_json: serde_json::Value = serde_json::from_slice(&start_body).unwrap();
    let oauth_state = start_json["state"].as_str().unwrap();

    let cb_without_cookie = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/auth/oauth/vk/callback?code=dummy&state={oauth_state}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cb_without_cookie.status(), StatusCode::FORBIDDEN);

    // 9. E03: Два мастера, витрина /@slug, загрузка фото WebP, SEO/noindex и 403 на чужую позицию
    let m1_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/sandbox-login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": format!("m1-{}@example.ru", uuid::Uuid::now_v7()),
                        "display_name": "Анна Керамика"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m1_login.status(), StatusCode::OK);
    let m1_cookie = m1_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let m2_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/sandbox-login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": format!("m2-{}@example.ru", uuid::Uuid::now_v7()),
                        "display_name": "Дмитрий Дерево"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m2_login.status(), StatusCode::OK);
    let m2_cookie = m2_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let slug1 = format!("anna-{}", &uuid::Uuid::now_v7().simple().to_string()[..8]);
    let slug2 = format!("dmitry-{}", &uuid::Uuid::now_v7().simple().to_string()[..8]);

    let p1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/master/profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "slug": slug1,
                        "display_name": "Мастерская Анны",
                        "specialty": "Авторская керамика",
                        "bio": "Ручная лепка и гончарный круг",
                        "city": "Москва",
                        "is_indexed": true,
                        "is_published": true,
                        "pickup_enabled": true,
                        "pickup_address": "ул. Покровка, 14",
                        "pickup_schedule": "Вт–Сб 12:00–20:00",
                        "pickup_contact": "+7 999 000-11-22",
                        "delivery_cdek_enabled": true,
                        "delivery_post_enabled": true,
                        "bonus_enabled": true,
                        "bonus_welcome_points": 200,
                        "bonus_percent": 7,
                        "bonus_max_redeem_percent": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p1.status(), StatusCode::OK);

    let p2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/master/profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "slug": slug2,
                        "display_name": "Столярная Дмитрия",
                        "is_indexed": false,
                        "is_published": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p2.status(), StatusCode::OK);

    // Создаём позицию у мастера 1.
    let created_item = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/catalog-items")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "category": "ready",
                        "title": "Кружка из каменной массы",
                        "description": "Обжиг 1220 °C, объём 320 мл",
                        "price_kopeks": 280000,
                        "prepay_mode": "percent",
                        "prepay_value": 30,
                        "duration_label": "В наличии",
                        "photos": [],
                        "is_active": true,
                        "sort_order": 0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created_item.status(), StatusCode::CREATED);
    let item_body = created_item.into_body().collect().await.unwrap().to_bytes();
    let item_json: serde_json::Value = serde_json::from_slice(&item_body).unwrap();
    let item_id = item_json["id"].as_str().unwrap().to_string();

    // Мастер 2 пытается удалить позицию мастера 1 -> 403 Forbidden (тенантная изоляция).
    let foreign_delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/master/catalog-items/{item_id}"))
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_delete.status(), StatusCode::FORBIDDEN);

    // Публичная витрина /@slug1 открывается без авторизации с реальным OG и без noindex.
    let pub_html1 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/@{slug1}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_html1.status(), StatusCode::OK);
    let html1 = String::from_utf8(
        pub_html1.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(html1.contains("Мастерская Анны"));
    assert!(html1.contains("id=\"mp-initial-state\""));
    assert!(!html1.contains("noindex, nofollow"));

    // Публичная витрина /@slug2 с is_indexed=false отдаёт noindex, nofollow.
    let pub_html2 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/@{slug2}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_html2.status(), StatusCode::OK);
    let html2 = String::from_utf8(
        pub_html2.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(html2.contains("Столярная Дмитрия"));
    assert!(html2.contains("noindex, nofollow"));

    // 10. E04: Размеченные QR-коды, макеты SVG/PNG/PDF, 403 на чужой QR и /q/{code} редирект с меткой
    let qr_code_slug = format!("fair-{}", &uuid::Uuid::now_v7().simple().to_string()[..8]);
    let qr_created = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/qr-codes")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "code": qr_code_slug,
                        "label": "Ярмарка 18 мая, стенд Б-4",
                        "welcome_bonus_points": 200,
                        "is_pinned": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qr_created.status(), StatusCode::CREATED);
    let qr_json: serde_json::Value = serde_json::from_slice(
        &qr_created.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let qr_id = qr_json["id"].as_str().unwrap().to_string();

    // Мастер 2 пытается скачать или удалить QR мастера 1 -> 403 Forbidden.
    let foreign_qr = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/master/qr-codes/{qr_id}/download?format=pdf"))
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_qr.status(), StatusCode::FORBIDDEN);

    // Мастер 1 скачивает SVG, PNG и векторный PDF.
    for (fmt, prefix) in [
        ("svg", b"<svg".as_slice()),
        ("png", b"\x89PNG".as_slice()),
        ("pdf", b"%PDF-1.4".as_slice()),
    ] {
        let dl = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/master/qr-codes/{qr_id}/download?format={fmt}"))
                    .header(header::COOKIE, &m1_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dl.status(), StatusCode::OK);
        let bytes = dl.into_body().collect().await.unwrap().to_bytes();
        assert!(bytes.starts_with(prefix), "unexpected {fmt} payload header");
    }

    // Сканирование /q/{code} -> 307 редирект на /@{slug1}?qr_src={code} + cookie mp_qr_src + scans_count = 1.
    let scan_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/q/{qr_code_slug}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(scan_res.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(
        scan_res.headers()[header::LOCATION],
        format!("/@{slug1}?qr_src={qr_code_slug}")
    );
    let has_qr_cookie = scan_res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|h| h.to_str().unwrap_or("").starts_with(&format!("mp_qr_src={qr_code_slug}")));
    assert!(has_qr_cookie, "/q/code must set persistent mp_qr_src cookie");

    let list_after = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/qr-codes")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_after.status(), StatusCode::OK);
    let list_json: serde_json::Value = serde_json::from_slice(
        &list_after.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(list_json[0]["scans_count"], 1);

    // 11. E05: Заказы (item + service), Idempotency-Key, СДЭК трек-номер, 403-изоляция и SSE Last-Event-ID
    let c1_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/sandbox-login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": format!("client1-{}@example.ru", uuid::Uuid::now_v7()),
                        "display_name": "Иван Петров"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(c1_login.status(), StatusCode::OK);
    let c1_cookie = c1_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Попытка списать бонусы без бонусного журнала отклоняется с 422.
    let bad_bonus = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/client/orders")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "master_slug": slug1,
                        "catalog_item_id": item_id,
                        "delivery_method": "pickup",
                        "bonus_used_points": 100
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_bonus.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let idem_key = format!("idem-{}", uuid::Uuid::now_v7());
    let create_payload = serde_json::json!({
        "master_slug": slug1,
        "catalog_item_id": item_id,
        "delivery_method": "cdek",
        "delivery_address": "Москва, ПВЗ СДЭК ул. Мясницкая, 24",
        "client_comment": "Упаковать как подарок",
        "source_qr_code": qr_code_slug
    })
    .to_string();

    let ord1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/client/orders")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .header("idempotency-key", &idem_key)
                .body(Body::from(create_payload.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ord1.status(), StatusCode::CREATED);
    let ord1_json: serde_json::Value =
        serde_json::from_slice(&ord1.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let order_id = ord1_json["id"].as_str().unwrap().to_string();
    assert_eq!(ord1_json["status"], "awaiting_payment");
    assert_eq!(ord1_json["prepay_kopeks"], 84000);

    // Повторный запрос с тем же Idempotency-Key возвращает тот же заказ без дублирования.
    let ord1_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/client/orders")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .header("idempotency-key", &idem_key)
                .body(Body::from(create_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ord1_dup.status(), StatusCode::CREATED);
    let ord1_dup_json: serde_json::Value =
        serde_json::from_slice(&ord1_dup.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ord1_dup_json["id"], order_id);

    // Мастер 2 пытается подтвердить оплату заказа мастера 1 -> 403 Forbidden.
    let foreign_confirm = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/confirm-payment"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "amount_kopeks": 84000,
                        "expected_paid_kopeks": 0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_confirm.status(), StatusCode::FORBIDDEN);

    // Клиент нажимает «Я оплатил», мастер 1 подтверждает предоплату, переводит в работу,
    // подтверждает доплату остатка, передаёт трек СДЭК и завершает заказ.
    let mark_paid = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/client/orders/{order_id}/mark-paid"))
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mark_paid.status(), StatusCode::OK);

    let confirm_prepay = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/confirm-payment"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "amount_kopeks": 84000,
                        "expected_paid_kopeks": 0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_prepay.status(), StatusCode::OK);
    let cp_json: serde_json::Value = serde_json::from_slice(
        &confirm_prepay.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(cp_json["status"], "paid_prepay");
    assert_eq!(cp_json["paid_kopeks"], 84000);

    // Повторное подтверждение предоплаты с устаревшим expected_paid_kopeks=0 -> 409 Conflict.
    let dup_confirm = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/confirm-payment"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "amount_kopeks": 84000,
                        "expected_paid_kopeks": 0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_confirm.status(), StatusCode::CONFLICT);

    // Клиент не может отменить уже оплаченный заказ -> 409 Conflict.
    let client_cancel_paid = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/client/orders/{order_id}/cancel"))
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(client_cancel_paid.status(), StatusCode::CONFLICT);

    let in_work = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/start-work"))
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(in_work.status(), StatusCode::OK);

    let confirm_rem = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/confirm-payment"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "amount_kopeks": 196000,
                        "expected_paid_kopeks": 84000
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_rem.status(), StatusCode::OK);
    let cr_json: serde_json::Value = serde_json::from_slice(
        &confirm_rem.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(cr_json["remaining_kopeks"], 0);

    let handover = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/handover"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "tracking_number": "CDEK-99482716",
                        "handover_note": "Отправлено со склада в Москве"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(handover.status(), StatusCode::OK);
    let ho_json: serde_json::Value =
        serde_json::from_slice(&handover.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ho_json["status"], "ready_handover");
    assert_eq!(ho_json["delivery_tracking_number"], "CDEK-99482716");

    let completed = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/orders/{order_id}/complete"))
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(completed.status(), StatusCode::OK);

    // Проверка SSE /api/v1/events/stream с Last-Event-ID: 0 — отдаёт досылку событий клиента.
    let sse_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events/stream")
                .header(header::COOKIE, &c1_cookie)
                .header("last-event-id", "0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_res.status(), StatusCode::OK);
    assert_eq!(sse_res.headers()["x-accel-buffering"], "no");
    let first_chunk = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        sse_res.into_body().frame(),
    )
    .await
    .expect("SSE stream should deliver replayed event")
    .expect("SSE frame expected")
    .expect("valid SSE frame")
    .into_data()
    .expect("data bytes");
    let sse_text = String::from_utf8(first_chunk.to_vec()).unwrap();
    assert!(sse_text.contains("order.created"), "unexpected SSE frame: {sse_text}");

    // 12. E06: Изолированная CRM, бонусный журнал bonus_ledger, 403-изоляция, склейка офлайн-клиента, экспорт CSV/XLSX и «Мои мастера»
    let m1_clients = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m1_clients.status(), StatusCode::OK);
    let m1_clients_json: serde_json::Value = serde_json::from_slice(
        &m1_clients.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(m1_clients_json["items"].as_array().unwrap().len(), 1);
    let crm_client_id = m1_clients_json["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        m1_clients_json["items"][0]["source_label"],
        "Ярмарка 18 мая, стенд Б-4"
    );
    // Приветственные 200 б. по QR + 7% от 2800 ₽ (196 б.) при завершении заказа = 396 б.
    assert_eq!(m1_clients_json["items"][0]["bonus_balance"], 396);
    assert_eq!(m1_clients_json["items"][0]["total_spent_kopeks"], 280000);

    // Мастер 2 видит 0 клиентов и получает 403 при попытке изменить карточку или начислить бонусы клиенту мастера 1.
    let m2_clients = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let m2_clients_json: serde_json::Value = serde_json::from_slice(
        &m2_clients.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(m2_clients_json["items"].as_array().unwrap().len(), 0);

    let foreign_crm_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/master/clients/{crm_client_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::from(
                    serde_json::json!({ "display_name": "Взлом", "notes": "" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_crm_patch.status(), StatusCode::FORBIDDEN);

    let foreign_bonus = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/clients/{crm_client_id}/bonuses"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m2_cookie)
                .header("idempotency-key", "foreign-b1")
                .body(Body::from(
                    serde_json::json!({ "delta_points": 50, "reason": "Тест" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_bonus.status(), StatusCode::FORBIDDEN);

    // Мастер 1 начисляет 104 балла с Idempotency-Key (итого 500); повтор с тем же ключом не дублирует начисление.
    for _ in 0..2 {
        let adj = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/master/clients/{crm_client_id}/bonuses"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &m1_cookie)
                    .header("idempotency-key", "manual-gift-1")
                    .body(Body::from(
                        serde_json::json!({ "delta_points": 104, "reason": "Подарок за отзыв" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(adj.status(), StatusCode::CREATED);
        let adj_json: serde_json::Value =
            serde_json::from_slice(&adj.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(adj_json["balance_after"], 500);
    }

    // Клиент списывает 300 баллов в следующем заказе -> итог 2500 ₽, баланс 200 б.; отмена возвращает 300 б. -> снова 500 б.
    let bonus_order = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/client/orders")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "master_slug": slug1,
                        "catalog_item_id": item_id,
                        "delivery_method": "pickup",
                        "bonus_used_points": 300
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bonus_order.status(), StatusCode::CREATED);
    let bo_json: serde_json::Value = serde_json::from_slice(
        &bonus_order.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(bo_json["total_kopeks"], 250000);
    let bo_id = bo_json["id"].as_str().unwrap().to_string();

    let cancel_bo = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/client/orders/{bo_id}/cancel"))
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cancel_bo.status(), StatusCode::OK);

    // «Мои мастера» клиента c1 возвращает строго мастера 1 с локальным балансом 500 б.
    let my_masters = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/client/masters")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(my_masters.status(), StatusCode::OK);
    let mm_json: serde_json::Value = serde_json::from_slice(
        &my_masters.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(mm_json["items"].as_array().unwrap().len(), 1);
    assert_eq!(mm_json["items"][0]["master_slug"], slug1);
    assert_eq!(mm_json["items"][0]["bonus_balance"], 500);

    // Экспорт CSV (UTF-8 BOM) и XLSX у мастера 1 содержит Ивана, а у мастера 2 — не содержит.
    let csv1 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients/export?format=csv")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csv1.status(), StatusCode::OK);
    let csv1_bytes = csv1.into_body().collect().await.unwrap().to_bytes();
    assert!(csv1_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(String::from_utf8_lossy(&csv1_bytes).contains("Иван Петров"));

    let xlsx1 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients/export?format=xlsx")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(xlsx1.status(), StatusCode::OK);
    let xlsx1_bytes = xlsx1.into_body().collect().await.unwrap().to_bytes();
    assert!(xlsx1_bytes.starts_with(b"PK\x03\x04"));

    let csv2 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients/export?format=csv")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let csv2_bytes = csv2.into_body().collect().await.unwrap().to_bytes();
    assert!(!String::from_utf8_lossy(&csv2_bytes).contains("Иван Петров"));

    // 13. E07: Каналы уведомлений, привязка бота через webhook, очередь jobs (FOR UPDATE SKIP LOCKED),
    // антиспам-лимит (2/нед) и прямой маршрут отписки в 1 клик /unsubscribe/{token}
    let ch_list = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/notifications/channels")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ch_list.status(), StatusCode::OK);
    let ch_json: serde_json::Value =
        serde_json::from_slice(&ch_list.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ch_json["channels"].as_array().unwrap().len(), 5);

    // Клиент c1 включает Email-канал (почта подтверждена при sandbox-login) и привязывает Telegram-бота.
    let toggle_email = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/notifications/channels/email/toggle")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(serde_json::json!({ "is_enabled": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(toggle_email.status(), StatusCode::OK);

    let start_tg = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/notifications/channels/telegram/start-bind")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_tg.status(), StatusCode::OK);
    let tg_bind: serde_json::Value =
        serde_json::from_slice(&start_tg.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let tg_token = tg_bind["sandbox_token"].as_str().unwrap().to_string();

    // Вебхук Telegram с неверным секретом -> 403 FORBIDDEN
    let bad_wh = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/telegram")
                .header(header::CONTENT_TYPE, "application/json")
                .header("X-Telegram-Bot-Api-Secret-Token", "wrong-secret")
                .body(Body::from(
                    serde_json::json!({
                        "message": { "chat": { "id": 99001122 }, "text": format!("/start {tg_token}") }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_wh.status(), StatusCode::FORBIDDEN);

    // Вебхук Telegram с корректным секретом -> 200 OK + bound = true
    let ok_wh = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/webhooks/telegram")
                .header(header::CONTENT_TYPE, "application/json")
                .header("X-Telegram-Bot-Api-Secret-Token", "test-tg-webhook-secret")
                .body(Body::from(
                    serde_json::json!({
                        "message": { "chat": { "id": 99001122 }, "text": format!("/start {tg_token}") }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_wh.status(), StatusCode::OK);
    let wh_json: serde_json::Value =
        serde_json::from_slice(&ok_wh.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(wh_json["bound"], true);

    // Клиент c1 подтверждает согласие на анонсы мастеров (152-ФЗ).
    let grant_mkt = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/consents")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "consent_type": "marketing_announcements",
                        "granted": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(grant_mkt.status(), StatusCode::OK);

    // Мастер 2 пытается отправить анонс с чужим qr1_id -> 403 FORBIDDEN.
    let foreign_qr_ann = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m2_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Чужой сегмент",
                        "body": "Попытка таргета на чужой QR-код.",
                        "target_qr_id": qr_id
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign_qr_ann.status(), StatusCode::FORBIDDEN);

    // Мастер 1 отправляет Анонс 1 по сегменту qr1_id -> 201 Created, 1 получатель (Иван).
    let ann1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .header("Idempotency-Key", "ann-smoke-1")
                .body(Body::from(
                    serde_json::json!({
                        "title": "Свежий обжиг после ярмарки",
                        "body": "В субботу в 12:00 достаём из печи новую серию кружек.",
                        "target_qr_id": qr_id
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ann1.status(), StatusCode::CREATED);
    let ann1_json: serde_json::Value =
        serde_json::from_slice(&ann1.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ann1_json["recipients_count"], 1);
    let m1_master_id = uuid::Uuid::parse_str(ann1_json["master_id"].as_str().unwrap()).unwrap();

    // Прокручиваем один тик воркера jobs (FOR UPDATE SKIP LOCKED) -> Email + Telegram доставлены, delivered_count == 1.
    let tick = messaging.process_pending_jobs_once(20).await.unwrap();
    assert_eq!(tick.claimed, 2);
    assert_eq!(tick.succeeded, 2);

    let m1_anns = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/announcements")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let m1_anns_json: serde_json::Value =
        serde_json::from_slice(&m1_anns.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m1_anns_json["items"][0]["delivered_count"], 1);

    // Клиент c1 видит анонс в своей ленте.
    let c1_anns = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/client/announcements")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let c1_anns_json: serde_json::Value =
        serde_json::from_slice(&c1_anns.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(c1_anns_json["items"].as_array().unwrap().len(), 1);
    assert_eq!(c1_anns_json["items"][0]["title"], "Свежий обжиг после ярмарки");

    // Анонсы 2 и 3 проходят без искусственного недельного лимита (решение владельца).
    let ann2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Мастер-класс в воскресенье",
                        "body": "Освободилось 2 места на гончарный круг в воскресенье."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ann2.status(), StatusCode::CREATED);

    let ann3 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Третий анонс за неделю",
                        "body": "Публикация проходит свободно без недельного ограничения."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ann3.status(), StatusCode::CREATED);

    // Прямая отписка в 1 клик по подписанному токену /unsubscribe/{token}
    let c1_me = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let c1_me_json: serde_json::Value =
        serde_json::from_slice(&c1_me.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let c1_user_id = uuid::Uuid::parse_str(c1_me_json["user"]["id"].as_str().unwrap()).unwrap();

    let unsub_tok = crypto
        .sign_unsubscribe_token(m1_master_id, c1_user_id)
        .unwrap();
    let bad_unsub = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/unsubscribe/{unsub_tok}tampered"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_unsub.status(), StatusCode::BAD_REQUEST);

    let preview_unsub = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/unsubscribe/{unsub_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview_unsub.status(), StatusCode::OK);

    // GET-префетч почтовых сканеров не отписывает пользователя без POST-подтверждения.
    let c1_anns_still = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/client/announcements")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let c1_anns_still_json: serde_json::Value = serde_json::from_slice(
        &c1_anns_still.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(c1_anns_still_json["items"].as_array().unwrap().len(), 3);

    let ok_unsub = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/unsubscribe/{unsub_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_unsub.status(), StatusCode::OK);

    // После POST-подтверждения отписки лента анонсов клиента от мастера 1 пуста,
    // а отложенные задачи доставки (ann2) пропускаются воркером без отправки.
    let tick_after_unsub = messaging.process_pending_jobs_once(20).await.unwrap();
    assert_eq!(tick_after_unsub.claimed, 0);

    let c1_anns_after = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/client/announcements")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let c1_anns_after_json: serde_json::Value = serde_json::from_slice(
        &c1_anns_after.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(c1_anns_after_json["items"].as_array().unwrap().len(), 0);

    // 14. E08: Агент-готовое Bearer API (полный цикл мастера исключительно через API без UI),
    // панель оператора (/api/v1/admin/*), жалобы, блокировка рассылок и 152-ФЗ обезличивание ПДн.
    let api_master_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/sandbox-login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": format!("apimaster-{}@example.ru", uuid::Uuid::now_v7()),
                        "display_name": "Агентный Мастер"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_master_login.status(), StatusCode::OK);
    let api_master_cookie = api_master_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Создаём профиль витрины (сессией) чтобы активировать MasterScope, затем выпускаем API-токен.
    let api_slug = format!("api-master-{}", &uuid::Uuid::now_v7().simple().to_string()[..8]);
    let init_prof = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/master/profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &api_master_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "slug": api_slug,
                        "display_name": "Мастерская через API",
                        "specialty": "Столярное дело",
                        "city": "Казань",
                        "is_published": true,
                        "is_indexed": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_prof.status(), StatusCode::OK);

    // Попытка выпустить токен с запрещённым scope announcements:send -> 403 FORBIDDEN.
    let bad_scope = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/api-tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &api_master_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "name": "Опасный агент",
                        "scopes": ["announcements:send"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_scope.status(), StatusCode::FORBIDDEN);

    // Выпуск валидного scoped-токена для ИИ-агента.
    let tok_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/api-tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &api_master_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "name": "ИИ-ассистент мастерской",
                        "scopes": [
                            "account:read",
                            "showcase:read",
                            "showcase:write",
                            "qr:read",
                            "qr:write",
                            "orders:read",
                            "orders:write",
                            "crm:read",
                            "crm:write",
                            "announcements:read"
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_res.status(), StatusCode::CREATED);
    let tok_json: serde_json::Value =
        serde_json::from_slice(&tok_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let bearer_raw = tok_json["raw_token"].as_str().unwrap().to_string();
    let token_id = tok_json["token"]["id"].as_str().unwrap().to_string();
    assert!(bearer_raw.starts_with("mp_live_"));
    let bearer_header = format!("Bearer {bearer_raw}");

    // Полный цикл мастера ИСКЛЮЧИТЕЛЬНО через Bearer API (без cookie и без UI):
    // витрина -> позиция -> QR -> CRM клиент -> заказы.
    let api_item = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/catalog-items")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::from(
                    serde_json::json!({
                        "category": "ready",
                        "title": "Разделочная доска из дуба",
                        "price_kopeks": 350000,
                        "prepay_mode": "none",
                        "prepay_value": 0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_item.status(), StatusCode::CREATED);

    let api_qr = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/qr-codes")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::from(
                    serde_json::json!({
                        "label": "Выставка столяров",
                        "welcome_bonus_points": 150,
                        "is_pinned": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_qr.status(), StatusCode::CREATED);

    let api_crm = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/clients")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::from(
                    serde_json::json!({
                        "display_name": "Офлайн Клиент API",
                        "notes": "Создан через агентный Bearer-токен"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_crm.status(), StatusCode::CREATED);

    let api_orders = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/orders")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_orders.status(), StatusCode::OK);

    // Агентный Bearer-токен НЕ может отправлять массовые анонсы (403) или выпускать новые токены (403).
    let api_ann_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Массовая рассылка агента",
                        "body": "Должна быть запрещена без подтверждения в сессии."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_ann_blocked.status(), StatusCode::FORBIDDEN);

    let api_mint_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/api-tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::from(
                    serde_json::json!({ "name": "Вложенный токен", "scopes": ["orders:read"] })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_mint_blocked.status(), StatusCode::FORBIDDEN);

    // Отзыв токена мастером -> немедленный 401 UNAUTHORIZED по старому Bearer.
    let revoke_tok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/master/api-tokens/{token_id}"))
                .header(header::COOKIE, &api_master_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoke_tok.status(), StatusCode::NO_CONTENT);

    let after_revoke = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/orders")
                .header(header::AUTHORIZATION, &bearer_header)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_revoke.status(), StatusCode::UNAUTHORIZED);

    // Клиент c1 отправляет жалобу на мастера m1; обычный пользователь получает 403 на /api/v1/admin/*.
    let report_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/client/reports")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "target_master_id": m1_master_id,
                        "reason": "spam",
                        "details": "Тестовая жалоба на частые рассылки."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(report_res.status(), StatusCode::CREATED);
    let rep_json: serde_json::Value = serde_json::from_slice(
        &report_res.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let report_id = rep_json["id"].as_str().unwrap().to_string();

    let non_op_admin = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/reports")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(non_op_admin.status(), StatusCode::FORBIDDEN);

    // Вход оператора платформы (DEV_SANDBOX=1) -> просмотр жалоб, блокировка рассылок m1, 152-ФЗ обезличивание c1.
    let op_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/sandbox-login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "email": format!("operator-{}@example.ru", uuid::Uuid::now_v7()),
                        "display_name": "Оператор Платформы",
                        "role": "operator"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(op_login.status(), StatusCode::OK);
    let op_cookie = op_login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let resolve_rep = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/admin/reports/{report_id}/resolve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &op_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "status": "resolved",
                        "resolution_note": "Ограничены рассылки по жалобе",
                        "block_broadcasts": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resolve_rep.status(), StatusCode::OK);

    // После блокировки рассылок мастер m1 получает 403 при попытке отправить анонс.
    let m1_ann_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/announcements")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Заблокированная рассылка",
                        "body": "Оператор ограничил отправку анонсов для этого мастера."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m1_ann_blocked.status(), StatusCode::FORBIDDEN);

    // 152-ФЗ удаление и обезличивание ПДн клиента c1 оператором.
    let anon_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/admin/users/{c1_user_id}/anonymize"))
                .header(header::COOKIE, &op_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anon_res.status(), StatusCode::OK);
    let anon_json: serde_json::Value =
        serde_json::from_slice(&anon_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(anon_json["anonymized_clients_count"], 1);
    assert!(anon_json["anonymized_orders_count"].as_i64().unwrap() >= 1);

    // Сессия обезличенного пользователя c1 немедленно отозвана -> 401.
    let c1_after_anon = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(c1_after_anon.status(), StatusCode::UNAUTHORIZED);

    // В CRM мастера 1 имя клиента обезличено, а финансовая статистика сохранена.
    let m1_clients_after = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/clients")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let m1_ca_json: serde_json::Value = serde_json::from_slice(
        &m1_clients_after.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(m1_ca_json["items"][0]["display_name"], "Удалённый клиент");
    assert!(m1_ca_json["items"][0]["email"].is_null());
    assert_eq!(m1_ca_json["items"][0]["total_spent_kopeks"], 280000);

    // Журнал аудита и состояние очереди jobs доступны оператору и не содержат ПДн.
    let audit_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/audit-log")
                .header(header::COOKIE, &op_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(audit_res.status(), StatusCode::OK);
    let audit_bytes = audit_res.into_body().collect().await.unwrap().to_bytes();
    let audit_text = String::from_utf8_lossy(&audit_bytes);
    assert!(audit_text.contains("pdn.user_anonymized"));
    assert!(audit_text.contains("api_token.created"));
    assert!(audit_text.contains("\"outcome\":\"denied\""));
    assert!(!audit_text.contains("Иван Петров"));

    let jobs_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/jobs")
                .header(header::COOKIE, &op_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(jobs_res.status(), StatusCode::OK);

    // 15. E10: Мультиканальные анонсы, контент-календарь (<= 14 дней), временный S3-буфер с немедленной очисткой,
    // агентские черновики (social:draft) и кросспостинг (Telegram + ВК + Instagram Reels контейнер).
    let tg_acc = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-accounts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "platform": "telegram_channel",
                        "display_name": "Керамика Анны (TG)",
                        "external_id": "@anna_ceramics_test"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tg_acc.status(), StatusCode::CREATED);
    let tg_acc_json: serde_json::Value =
        serde_json::from_slice(&tg_acc.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let tg_acc_id = tg_acc_json["id"].as_str().unwrap().to_string();

    let ig_acc = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-accounts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "platform": "instagram",
                        "display_name": "anna.ceramics",
                        "external_id": "17841400123456789",
                        "access_token": "IGQWRP_test_long_lived_token_12345"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ig_acc.status(), StatusCode::CREATED);
    let ig_acc_json: serde_json::Value =
        serde_json::from_slice(&ig_acc.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let ig_acc_id = ig_acc_json["id"].as_str().unwrap().to_string();

    // Presign + fallback upload временного видеофайла в буфер
    let presign_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-media/presign")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "mime_type": "video/mp4",
                        "size_bytes": 1024,
                        "width": 1080,
                        "height": 1920,
                        "duration_sec": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(presign_res.status(), StatusCode::CREATED);
    let presign_json: serde_json::Value =
        serde_json::from_slice(&presign_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let media_id = presign_json["asset"]["id"].as_str().unwrap().to_string();
    let upload_url = presign_json["upload_url"].as_str().unwrap().to_string();

    let up_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(&upload_url)
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(vec![0u8; 512]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::OK);

    // Мастер 1 получает 307 предпросмотр своего медиа, а чужой мастер 2 получает 403
    let prev_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/master/social-media/{media_id}/preview"))
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_ok.status(), StatusCode::TEMPORARY_REDIRECT);

    let prev_forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/master/social-media/{media_id}/preview"))
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prev_forbidden.status(), StatusCode::FORBIDDEN);

    // Планирование дальше 14 дней отклоняется (422)
    let too_far = (chrono::Utc::now() + chrono::Duration::days(16)).to_rfc3339();
    let far_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Слишком далеко",
                        "body": "Больше 14 дней",
                        "scheduled_at": too_far,
                        "targets": [{"social_account_id": tg_acc_id, "post_kind": "post"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(far_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Создаём мультиканальную публикацию: Telegram-канал + Instagram Reel + буферное видео
    let post_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Новый обжиг в студии",
                        "body": "Показываю процесс глазурования новой серии кружек.",
                        "media_ids": [media_id],
                        "targets": [
                            {"social_account_id": tg_acc_id, "post_kind": "post"},
                            {"social_account_id": ig_acc_id, "post_kind": "reel"}
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_res.status(), StatusCode::CREATED);
    let post_json: serde_json::Value =
        serde_json::from_slice(&post_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let post_id = post_json["id"].as_str().unwrap().to_string();

    // Изоляция: чужой мастер (m2) не может отменить пост мастера 1 -> 403
    let m2_cancel = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/master/social-posts/{post_id}"))
                .header(header::COOKIE, &m2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m2_cancel.status(), StatusCode::FORBIDDEN);

    // Тик 1 воркера: TG публикуется сразу, IG Reel переходит в awaiting_container (буфер пока НЕ удаляется!).
    let tick1 = social.process_social_jobs_once(20).await.unwrap();
    assert_eq!(tick1.published, 1);
    assert_eq!(tick1.pending_container, 1);
    assert_eq!(tick1.purged_media, 0);

    // В DEV_SANDBOX poll_after_secs=0, поэтому на Тике 2 IG публикуется и буфер немедленно очищается!
    let tick2 = social.process_social_jobs_once(20).await.unwrap();
    assert_eq!(tick2.published, 1);
    assert_eq!(tick2.purged_media, 1);

    // Проверяем, что публикация в статусе published, а буферное медиа удалено (deleted_at IS NOT NULL).
    let list_posts_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/social-posts")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_posts_res.status(), StatusCode::OK);
    let lp_json: serde_json::Value =
        serde_json::from_slice(&list_posts_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(lp_json["items"][0]["status"], "published");
    assert!(lp_json["items"][0]["media"][0]["deleted_at"].is_string());

    // Агентский API-токен с social:draft создаёт черновик на подтверждение, но получает 403 на прямую публикацию.
    let draft_tok_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/api-tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "name": "ИИ-редактор черновиков",
                        "scopes": ["social:read", "social:draft"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(draft_tok_res.status(), StatusCode::CREATED);
    let draft_tok_json: serde_json::Value = serde_json::from_slice(
        &draft_tok_res.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let draft_bearer = format!("Bearer {}", draft_tok_json["raw_token"].as_str().unwrap());

    let agent_pub_denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &draft_bearer)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Попытка прямой публикации",
                        "body": "Без social:write нельзя",
                        "save_as_draft": false,
                        "targets": [{"social_account_id": tg_acc_id, "post_kind": "post"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(agent_pub_denied.status(), StatusCode::FORBIDDEN);

    let agent_draft_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &draft_bearer)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Черновик от ИИ-агента",
                        "body": "Предлагаю опубликовать анонс мастер-класса в пятницу.",
                        "save_as_draft": true,
                        "publish_to_clients": true,
                        "targets": [{"social_account_id": tg_acc_id, "post_kind": "post"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(agent_draft_ok.status(), StatusCode::CREATED);
    let agent_draft_json: serde_json::Value = serde_json::from_slice(
        &agent_draft_ok.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let agent_draft_id = agent_draft_json["id"].as_str().unwrap().to_string();
    assert_eq!(agent_draft_json["status"], "draft");
    assert_eq!(agent_draft_json["created_by_agent"], true);

    // Выпускаем токен social:write и проверяем:
    // 1) social:write не может утвердить черновик с publish_to_clients=true (только мастер) -> 403
    // 2) social:write не может дублировать пост с publish_to_clients=true сразу в очередь -> 403
    // 3) social:draft не может редактировать уже scheduled пост -> 403
    let write_tok_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/api-tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "name": "ИИ-планировщик соцсетей",
                        "scopes": ["social:read", "social:write"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(write_tok_res.status(), StatusCode::CREATED);
    let write_tok_json: serde_json::Value = serde_json::from_slice(
        &write_tok_res.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let write_bearer = format!("Bearer {}", write_tok_json["raw_token"].as_str().unwrap());

    let approve_clients_denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/master/social-posts/{agent_draft_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &write_bearer)
                .body(Body::from(
                    serde_json::json!({ "approve_and_schedule": true }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_clients_denied.status(), StatusCode::FORBIDDEN);

    let dup_clients_denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/social-posts/{agent_draft_id}/duplicate"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &write_bearer)
                .body(Body::from(serde_json::json!({ "as_draft": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_clients_denied.status(), StatusCode::FORBIDDEN);

    // Планируем пост на +3 дня с общим буферным медиа, дублируем его в черновик,
    // отменяем оригинал и проверяем:
    // - social:draft не может править scheduled-пост (403)
    // - при отмене оригинала общее медиа НЕ удаляется, т.к. используется дубликатом!
    let presign2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-media/presign")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "mime_type": "image/png",
                        "size_bytes": 128,
                        "width": 1080,
                        "height": 1920
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(presign2.status(), StatusCode::CREATED);
    let presign2_json: serde_json::Value =
        serde_json::from_slice(&presign2.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let media2_id = presign2_json["asset"]["id"].as_str().unwrap().to_string();
    let upload2_url = presign2_json["upload_url"].as_str().unwrap().to_string();
    let up2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(&upload2_url)
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(vec![1u8; 128]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up2.status(), StatusCode::OK);

    let sched_time = (chrono::Utc::now() + chrono::Duration::days(3)).to_rfc3339();
    let sched_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Запланированный пост",
                        "body": "Выйдет через 3 дня",
                        "scheduled_at": sched_time,
                        "media_ids": [media2_id],
                        "targets": [{"social_account_id": tg_acc_id, "post_kind": "post"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sched_post.status(), StatusCode::CREATED);
    let sched_post_json: serde_json::Value = serde_json::from_slice(
        &sched_post.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let sched_post_id = sched_post_json["id"].as_str().unwrap().to_string();

    // social:draft получает 403 при попытке редактировать scheduled-пост
    let draft_patch_sched = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/master/social-posts/{sched_post_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &draft_bearer)
                .body(Body::from(
                    serde_json::json!({ "title": "Подмена текста" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(draft_patch_sched.status(), StatusCode::FORBIDDEN);

    // Дублируем в черновик (переиспользует media2_id), затем отменяем оригинал -> media2_id остаётся живым!
    let dup_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/master/social-posts/{sched_post_id}/duplicate"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(serde_json::json!({ "as_draft": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_ok.status(), StatusCode::CREATED);

    let cancel_orig = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/master/social-posts/{sched_post_id}"))
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cancel_orig.status(), StatusCode::OK);
    let cancel_orig_json: serde_json::Value = serde_json::from_slice(
        &cancel_orig.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(cancel_orig_json["status"], "cancelled");
    assert!(cancel_orig_json["media"][0]["deleted_at"].is_null());

    // Запланированный пост с publish_to_clients=true не может быть изменён ИИ-агентом (даже с social:write) -> 403
    let sched_clients_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/master/social-posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::from(
                    serde_json::json!({
                        "title": "Клиентская рассылка мастера",
                        "body": "Приглашаем на открытие новой коллекции кружек.",
                        "scheduled_at": sched_time,
                        "publish_to_clients": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sched_clients_post.status(), StatusCode::CREATED);
    let sched_clients_json: serde_json::Value = serde_json::from_slice(
        &sched_clients_post.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    let sched_clients_id = sched_clients_json["id"].as_str().unwrap().to_string();

    let agent_patch_clients_denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/master/social-posts/{sched_clients_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &write_bearer)
                .body(Body::from(
                    serde_json::json!({ "body": "Подменённый текст рассылки клиентам" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(agent_patch_clients_denied.status(), StatusCode::FORBIDDEN);

    // Проверяем маршрут старта Instagram OAuth (возвращает signed state + configured=false без ключей)
    let ig_oauth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/master/social-accounts/instagram/oauth-start")
                .header(header::COOKIE, &m1_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ig_oauth.status(), StatusCode::OK);
    let ig_oauth_json: serde_json::Value =
        serde_json::from_slice(&ig_oauth.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ig_oauth_json["configured"], false);
    assert!(ig_oauth_json["state"].as_str().unwrap().contains('.'));
}
