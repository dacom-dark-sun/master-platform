use crate::http::error::ApiError;
use crate::http::extractors::AuthUser;
use crate::http::AppState;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use master_platform_domain::realtime::RealtimeEvent;
use master_platform_domain::DomainError;
use serde::Serialize;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};
use tokio_stream::wrappers::ReceiverStream;

#[derive(Debug, Serialize)]
struct SseEnvelope<'a> {
    event_id: i64,
    #[serde(rename = "type")]
    event_type: &'a str,
    occurred_at: chrono::DateTime<chrono::Utc>,
    payload: &'a master_platform_domain::realtime::RealtimePayload,
}

fn format_sse_event(ev: &RealtimeEvent) -> Event {
    let envelope = SseEnvelope {
        event_id: ev.id,
        event_type: &ev.event_type,
        occurred_at: ev.occurred_at,
        payload: &ev.payload,
    };
    let data = serde_json::to_string(&envelope).unwrap_or_else(|_| "{}".to_string());
    Event::default()
        .id(ev.id.to_string())
        .event(ev.event_type.clone())
        .data(data)
}

#[utoipa::path(
    get,
    path = "/api/v1/events/stream",
    tag = "realtime",
    responses(
        (status = 200, description = "Поток живых SSE-событий пользователя (Last-Event-ID, heartbeat 20 сек)", content_type = "text/event-stream"),
        (status = 401, description = "Требуется авторизация")
    )
)]
pub async fn events_stream(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    auth.require_session_only()?;
    let bus = state.realtime.clone().ok_or_else(|| {
        ApiError(DomainError::ServiceUnavailable(
            "Шина событий недоступна без базы данных".into(),
        ))
    })?;

    let user_id = auth.0.user.id;
    let last_event_id = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|id| *id >= 0);

    // Подписываемся на broadcast ДО досылки из БД, чтобы не потерять события в зазоре.
    let mut rx = bus.subscribe();
    let replay = if let Some(since_id) = last_event_id {
        bus.replay_since(user_id, since_id, 100).await.unwrap_or_default()
    } else {
        Vec::new()
    };

    let (tx, stream_rx) = mpsc::channel::<Result<Event, Infallible>>(64);
    tokio::spawn(async move {
        let mut last_sent_id = last_event_id.unwrap_or(0);

        for ev in replay {
            last_sent_id = last_sent_id.max(ev.id);
            if tx.send(Ok(format_sse_event(&ev))).await.is_err() {
                return;
            }
        }

        loop {
            tokio::select! {
                _ = tx.closed() => break,
                msg = rx.recv() => match msg {
                    Ok(ev) => {
                        if ev.recipient_user_id != user_id || ev.id <= last_sent_id {
                            continue;
                        }
                        last_sent_id = ev.id;
                        if tx.send(Ok(format_sse_event(&ev))).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        if let Ok(missed) = bus.replay_since(user_id, last_sent_id, 100).await {
                            for ev in missed {
                                if ev.id <= last_sent_id {
                                    continue;
                                }
                                last_sent_id = ev.id;
                                if tx.send(Ok(format_sse_event(&ev))).await.is_err() {
                                    return;
                                }
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    });

    let sse = Sse::new(ReceiverStream::new(stream_rx)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    );

    let mut resp = sse.into_response();
    resp.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    resp.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    Ok(resp)
}
