mod probe;

use std::{process::ExitCode, time::Duration};

use tracing_subscriber::EnvFilter;
use yunova_server::{AppState, config::Config, db, router};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=off".into()),
        )
        .json()
        .init();
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--healthcheck"] {
        let bind = std::env::var("YUNOVA_BIND").unwrap_or_else(|_| "127.0.0.1:8096".into());
        return if bind.parse().is_ok_and(probe::check) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    if args == ["--migrate"] {
        return match migrate().await {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                tracing::error!(message, "数据库迁移失败");
                ExitCode::FAILURE
            }
        };
    }
    if !args.is_empty() {
        tracing::error!("仅接受 --healthcheck、--migrate 或不带参数运行");
        return ExitCode::FAILURE;
    }
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!(message, "服务退出");
            ExitCode::FAILURE
        }
    }
}

async fn migrate() -> Result<(), &'static str> {
    let config = Config::from_env()?;
    let pool = config.pool();
    db::migrate(&pool).await.map_err(|_| "数据库迁移失败")?;
    pool.close().await;
    tracing::info!("数据库迁移完成");
    Ok(())
}

async fn run() -> Result<(), &'static str> {
    let config = Config::from_env()?;
    let pool = config.pool();
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .map_err(|_| "无法绑定监听地址")?;
    let address = listener.local_addr().map_err(|_| "无法读取监听地址")?;
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: config.health_timeout,
    });
    tracing::info!(%address, "HTTP 服务已启动");
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    let server = axum::serve(listener, app).with_graceful_shutdown(async {
        let _ = stop_rx.await;
    });
    let server = std::future::IntoFuture::into_future(server);
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result.map_err(|_| "HTTP 服务异常停止")?,
        result = shutdown_signal() => {
            result?;
            tracing::info!("接收到退出信号，停止接受新请求");
            let _ = stop_tx.send(());
            match tokio::time::timeout(Duration::from_secs(10), &mut server).await {
                Ok(Ok(())) => {},
                Ok(Err(_)) => return Err("HTTP 服务关闭失败"),
                Err(_) => tracing::warn!("HTTP 优雅关闭超时，终止剩余连接"),
            }
        }
    }
    // 若 SQL 仍未返回，连接池关闭同样有界。
    if tokio::time::timeout(Duration::from_secs(2), pool.close())
        .await
        .is_err()
    {
        tracing::warn!("数据库连接池关闭超时");
    }
    Ok(())
}

async fn shutdown_signal() -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .map_err(|_| "无法注册 SIGTERM")?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result.map_err(|_| "无法监听 Ctrl-C")?,
            _ = terminate.recv() => {},
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c()
        .await
        .map_err(|_| "无法监听 Ctrl-C")?;
    Ok(())
}
