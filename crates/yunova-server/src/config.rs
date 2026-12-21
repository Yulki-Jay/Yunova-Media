use std::{net::SocketAddr, str::FromStr, time::Duration};

use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

// 不实现 Debug，避免未来日志无意输出数据库连接选项。
pub struct Config {
    pub bind: SocketAddr,
    pub health_timeout: Duration,
    database: PgConnectOptions,
    max_connections: u32,
}

impl Config {
    pub fn from_env() -> Result<Self, &'static str> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        let bind = get("YUNOVA_BIND")
            .unwrap_or_else(|| "127.0.0.1:8096".into())
            .parse()
            .map_err(|_| "YUNOVA_BIND 必须是有效 IP:端口")?;
        let url = get("DATABASE_URL").ok_or("缺少 DATABASE_URL")?;
        // 解析错误故意不携带原值或底层错误，连接串可能包含凭据。
        if !url.starts_with("postgres://") && !url.starts_with("postgresql://") {
            return Err("DATABASE_URL 必须是 PostgreSQL URL");
        }
        let database = PgConnectOptions::from_str(&url).map_err(|_| "DATABASE_URL 无效")?;
        let max_connections = bounded(&get, "YUNOVA_DB_MAX_CONNECTIONS", 4, 1, 64)?;
        let health_ms = bounded(&get, "YUNOVA_HEALTH_TIMEOUT_MS", 1000, 50, 10000)?;
        Ok(Self {
            bind,
            health_timeout: Duration::from_millis(u64::from(health_ms)),
            database,
            max_connections,
        })
    }

    pub fn pool(&self) -> PgPool {
        PgPoolOptions::new()
            .max_connections(self.max_connections)
            .min_connections(0)
            .acquire_timeout(self.health_timeout)
            .idle_timeout(Duration::from_secs(60))
            .connect_lazy_with(self.database.clone())
    }
}

fn bounded(
    get: &impl Fn(&str) -> Option<String>,
    key: &str,
    default: u32,
    min: u32,
    max: u32,
) -> Result<u32, &'static str> {
    let value = get(key)
        .map(|raw| raw.parse::<u32>())
        .transpose()
        .map_err(|_| "数据库连接预算或探针超时配置不是整数")?
        .unwrap_or(default);
    if !(min..=max).contains(&value) {
        return Err("数据库连接预算或探针超时超出允许范围");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(extra: &[(&str, &str)]) -> Result<Config, &'static str> {
        Config::from_lookup(|key| {
            extra
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| (*value).to_owned())
                .or_else(|| (key == "DATABASE_URL").then(|| "postgresql://localhost/media".into()))
        })
    }

    #[test]
    fn defaults_are_bounded_and_loopback_only() {
        let config = config(&[]).unwrap();
        assert!(config.bind.ip().is_loopback());
        assert_eq!(config.max_connections, 4);
        assert_eq!(config.health_timeout, Duration::from_secs(1));
    }

    #[test]
    fn rejects_missing_or_invalid_settings_without_echoing_secrets() {
        assert!(Config::from_lookup(|_| None).is_err());
        for extra in [
            vec![("YUNOVA_BIND", "invalid")],
            vec![("DATABASE_URL", "mysql://user:do-not-log@host/db")],
            vec![("YUNOVA_DB_MAX_CONNECTIONS", "0")],
            vec![("YUNOVA_DB_MAX_CONNECTIONS", "65")],
            vec![("YUNOVA_HEALTH_TIMEOUT_MS", "-1")],
            vec![("YUNOVA_HEALTH_TIMEOUT_MS", "49")],
            vec![("YUNOVA_HEALTH_TIMEOUT_MS", "10001")],
        ] {
            let result = config(&extra);
            assert!(result.is_err());
            assert!(!result.err().unwrap().contains("do-not-log"));
        }
    }
}
