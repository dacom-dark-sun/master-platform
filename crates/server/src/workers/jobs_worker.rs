use master_platform_application::messaging::MessagingService;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

/// Фоновый воркер очереди `jobs` (`FOR UPDATE SKIP LOCKED`, backoff и мягкое завершение).
pub async fn run_jobs_worker(
    messaging: Arc<MessagingService>,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut ticker = tokio::time::interval(Duration::from_secs(2));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    tracing::info!("jobs worker shutting down gracefully");
                    break;
                }
            }
            _ = ticker.tick() => {
                match messaging.process_pending_jobs_once(20).await {
                    Ok(summary) if summary.claimed > 0 => {
                        tracing::info!(
                            claimed = summary.claimed,
                            succeeded = summary.succeeded,
                            retried = summary.retried,
                            failed = summary.failed,
                            "processed background delivery jobs batch"
                        );
                    }
                    Ok(_) => {}
                    Err(_) => {
                        tracing::warn!("background delivery jobs tick failed");
                    }
                }
            }
        }
    }
}
