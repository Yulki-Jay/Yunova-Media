mod probe;

use std::{io::Read, process::ExitCode, sync::Arc, time::Duration};

use tokio::sync::watch;
use tracing_subscriber::EnvFilter;
use yunova_server::{AppState, auth, config::Config, db, playback, router, worker};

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
    if args.len() == 2 && matches!(args[0].as_str(), "--bootstrap-admin" | "--create-user") {
        return match create_user(args[1].clone(), args[0] == "--bootstrap-admin").await {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                tracing::error!(message, "本地用户创建失败");
                ExitCode::FAILURE
            }
        };
    }
    if !args.is_empty() {
        tracing::error!(
            "仅接受 --healthcheck、--migrate、--bootstrap-admin USERNAME、--create-user USERNAME 或不带参数运行"
        );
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
        metrics: Arc::new(yunova_server::Metrics::default()),
    });
    tracing::info!(%address, "HTTP 服务已启动");
    let (worker_stop_tx, worker_stop_rx) = watch::channel(false);
    let scan_stop_rx = worker_stop_rx.clone();
    let worker_pool = pool.clone();
    let worker_task = tokio::spawn(async move {
        worker::scan::run(worker_pool, scan_stop_rx).await;
    });
    let drive_pool = pool.clone();
    let drive_stop_rx = worker_stop_rx.clone();
    let drive_worker_task = tokio::spawn(async move {
        worker::drive::run(drive_pool, drive_stop_rx).await;
    });
    let metadata_pool = pool.clone();
    let metadata_stop_rx = worker_stop_rx.clone();
    let metadata_worker_task = tokio::spawn(async move {
        worker::metadata::run(metadata_pool, metadata_stop_rx).await;
    });
    let probe_pool = pool.clone();
    let probe_stop_rx = worker_stop_rx.clone();
    let probe_worker_task = tokio::spawn(async move {
        worker::probe::run(probe_pool, probe_stop_rx).await;
    });
    let playback_pool = pool.clone();
    let playback_stop_rx = worker_stop_rx.clone();
    let playback_worker_task = tokio::spawn(async move {
        playback::worker::run(playback_pool, playback_stop_rx).await;
    });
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
    let _ = worker_stop_tx.send(true);
    for (name, task) in [
        ("扫描 worker", worker_task),
        ("媒体探测 worker", probe_worker_task),
        ("Drive 同步 worker", drive_worker_task),
        ("元数据 worker", metadata_worker_task),
        ("播放会话 worker", playback_worker_task),
    ] {
        if tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .is_err()
        {
            tracing::warn!("{name} 关闭超时");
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

async fn create_user(name: String, admin: bool) -> Result<(), &'static str> {
    // 密码只从有界 stdin 读取，拒绝交互终端以防终端回显；不接受 argv 或记录密码。
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        return Err("请通过受保护的管道或文件向 stdin 提供密码；不接受终端输入");
    }
    let mut password = String::new();
    std::io::stdin()
        .take(1027)
        .read_to_string(&mut password)
        .map_err(|_| "读取密码失败")?;
    if password.ends_with('\n') {
        password.pop();
        if password.ends_with('\r') {
            password.pop();
        }
    }
    let config = Config::from_env()?;
    let pool = config.pool();
    let result = auth::create_local_user(&pool, name, password, admin).await;
    pool.close().await;
    result?;
    tracing::info!("本地用户已创建");
    Ok(())
}
