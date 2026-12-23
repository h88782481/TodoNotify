//! TodoNotify：定时提醒服务。
//!
//! 启动顺序：日志 → 配置 → 建库建表 → 载入节假日 → 后台同步节假日、启动调度引擎 → HTTP 服务；
//! 收到退出信号后先停 HTTP，再等引擎把手上这一轮发完。

mod core;
mod modules;

use std::io::IsTerminal;

use tracing_subscriber::EnvFilter;

use crate::core::{config::Config, db, state::AppState, time};
use crate::modules::{calendar, reminder::engine};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // rmcp 在 info 级给每个请求记好几行，默认不看。
    tracing_subscriber::fmt()
        .with_ansi(std::io::stdout().is_terminal())
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,rmcp=warn")))
        .init();

    let cfg = Config::from_env()?;
    time::init(cfg.tz);
    let db = db::connect(&cfg.data_dir).await?;
    modules::migrate(&db).await?;
    let calendar = calendar::service::load(&db, cfg.tz).await?;
    let st = AppState::new(cfg, db, calendar)?;
    calendar::service::spawn(st.clone());
    let engine = engine::spawn(st.clone());

    let listener = tokio::net::TcpListener::bind(&st.cfg.bind_addr).await?;
    tracing::info!("listening on http://{}", listener.local_addr()?);
    axum::serve(listener, modules::routes(st)).with_graceful_shutdown(shutdown_signal()).await?;
    engine.shutdown().await;
    Ok(())
}

/// 等 Ctrl-C 或 SIGTERM。
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
    tracing::info!("shutting down");
}
