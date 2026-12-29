use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use master_platform_application::health::CheckHealth;
use master_platform_infrastructure::postgres::NoopHealthChecker;
use master_platform_server::http::{build_router, AppState};
use std::sync::Arc;
use tower::ServiceExt;

fn test_router(dev_sandbox: bool) -> axum::Router {
    let state = AppState {
        check_health: Arc::new(CheckHealth::new(Arc::new(NoopHealthChecker), dev_sandbox)),
        public_url: "https://example.test".to_string(),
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
async fn postgres_migrations_and_healthcheck_succeed_when_db_configured() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    let pool = master_platform_infrastructure::postgres::connect_pool(&database_url)
        .await
        .expect("connect_pool should succeed against CI PostgreSQL");
    master_platform_infrastructure::postgres::run_migrations(&pool)
        .await
        .expect("first run_migrations should succeed");
    master_platform_infrastructure::postgres::run_migrations(&pool)
        .await
        .expect("repeated run_migrations should be idempotent");

    let checker = master_platform_infrastructure::postgres::PgHealthChecker::new(pool);
    let state = AppState {
        check_health: Arc::new(CheckHealth::new(Arc::new(checker), false)),
        public_url: "https://example.test".to_string(),
        dev_sandbox: false,
    };
    let res = build_router(state)
        .oneshot(Request::builder().uri("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["database"], "ok");
}
