use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use chrono::Datelike;
use datenaow::config::Config;
use datenaow::infrastructure::email::{SmtpEmailSender, SmtpSettings};
use datenaow::infrastructure::{db, telemetry};
use datenaow::modules::date_plans::infrastructure::{
    LOCATION_SWEEP_PERIOD, PgDatePlanRepository, run_location_sweep,
};
use datenaow::modules::gifts::domain::services::qixi;
use datenaow::modules::gifts::infrastructure::{OCCASION_SWEEP_PERIOD, run_occasion_sweep};
use datenaow::shared::clock::{Clock, SystemClock};
use datenaow::shared::time::vn_today;
use datenaow::{AppState, build_router};
use tokio::sync::watch;

/// How long shutdown waits for the running sweeps (location and occasion)
/// to finish, both within one budget.
const SWEEP_STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// Warns when the Qixi table (plan 4 Appendix A) has no date for next year
/// in Vietnam time. Checked at start-up, not in a test, so no test turns red
/// on some future day.
fn warn_if_qixi_table_ends(clock: &dyn Clock) {
    let Some(next_year) = vn_today(clock.now()).year().checked_add(1) else {
        return;
    };
    if qixi::date(next_year).is_none() {
        tracing::warn!(
            next_year,
            last_year = qixi::LAST_YEAR,
            "Qixi (That tich) table does not cover next year; extend gifts::domain::services::qixi (plan 4 Appendix A)"
        );
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    telemetry::init()?;

    let config = Config::from_env()?;
    tracing::debug!(?config, "configuration loaded");

    let db = db::connect(&config.database_url)
        .await
        .context("failed to connect to PostgreSQL")?;

    sqlx::migrate!()
        .run(&db)
        .await
        .context("failed to run database migrations")?;
    tracing::info!("database migrations applied");

    let mailer = SmtpEmailSender::new(SmtpSettings {
        host: &config.smtp_host,
        port: config.smtp_port,
        from: &config.smtp_from,
        tls: config.smtp_tls,
        credentials: config.smtp_credentials.as_ref(),
    })
    .context("failed to configure the SMTP sender")?;

    let bind_addr = config.bind_addr;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    warn_if_qixi_table_ends(clock.as_ref());
    let sweep_repo = PgDatePlanRepository::new(db.clone());
    let occasion_sweep_pool = db.clone();
    let state = AppState::new(config, db, clock.clone(), Arc::new(mailer))
        .context("failed to build application state")?;
    // After the migrations, so the seeded dictionary exists (P19).
    state.text_analysis.warm_up().await;
    let router = build_router(state);

    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("failed to bind {bind_addr}"))?;
    tracing::info!(%bind_addr, "listening");

    // One shutdown signal for the server and the background sweeps.
    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        shutdown_signal().await;
        stop_tx.send_replace(true);
    });

    // Hourly sweep of stale locations (P48, DECISIONS #39); the first run
    // is at boot.
    let location_sweep = tokio::spawn(run_location_sweep(
        sweep_repo,
        clock.clone(),
        LOCATION_SWEEP_PERIOD,
        stopped(stop_rx.clone()),
    ));
    // Hourly sweep of occasion states over 30 days old (P62, extends
    // DECISIONS #39); the first run is at boot too. It never creates a
    // reminder.
    let occasion_sweep = tokio::spawn(run_occasion_sweep(
        occasion_sweep_pool,
        clock,
        OCCASION_SWEEP_PERIOD,
        stopped(stop_rx.clone()),
    ));

    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stopped(stop_rx))
    .await
    .context("server error")?;

    // The server returns only after the signal, so the sweeps are stopping
    // too; wait for both to finish their current run, together, but not
    // past `docker stop`'s 10-second grace period.
    let sweeps = async { tokio::join!(location_sweep, occasion_sweep) };
    match tokio::time::timeout(SWEEP_STOP_TIMEOUT, sweeps).await {
        Ok((location, occasion)) => {
            if let Err(error) = location {
                tracing::error!(%error, "location sweep task failed");
            }
            if let Err(error) = occasion {
                tracing::error!(%error, "occasion sweep task failed");
            }
        }
        Err(_) => tracing::warn!("sweeps did not stop in time; exiting anyway"),
    }
    tracing::info!("server stopped");
    Ok(())
}

/// Resolves once the shutdown signal has been received. If the signal task
/// is gone without sending, never resolves (as a failed signal listener
/// already does).
async fn stopped(mut stop: watch::Receiver<bool>) {
    if stop.wait_for(|&stop| stop).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Resolves on Ctrl+C, or on SIGTERM on Unix (sent by `docker stop`).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for Ctrl+C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received, draining connections");
}
