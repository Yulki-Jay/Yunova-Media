# 部署与运行

## 本机运行（已验证）

先安装并锁定 Rust 1.100.1（仓库根目录的 `rust-toolchain.toml`），准备 PostgreSQL 18。服务只读取 `DATABASE_URL`，默认不会自动迁移 schema；首次部署或升级先显式运行迁移：

```bash
export DATABASE_URL='postgresql://yunova:密码@127.0.0.1:5432/yunova?sslmode=disable'
PATH="$HOME/.cargo/bin:$PATH" cargo run -p yunova-server -- --migrate
export YUNOVA_BIND='127.0.0.1:8096'
PATH="$HOME/.cargo/bin:$PATH" cargo run -p yunova-server
```

端点：

```bash
curl -i http://127.0.0.1:8096/api/v1/health/live
curl -i http://127.0.0.1:8096/api/v1/health/ready
```

身份首次初始化需显式迁移后从 stdin 创建管理员；密码不会出现在命令行参数或日志中：

```bash
PATH="$HOME/.cargo/bin:$PATH" cargo run -p yunova-server -- --migrate
read -r -s YUNOVA_BOOTSTRAP_PASSWORD
printf '%s\n' "$YUNOVA_BOOTSTRAP_PASSWORD" | PATH="$HOME/.cargo/bin:$PATH" cargo run -p yunova-server -- --bootstrap-admin admin
unset YUNOVA_BOOTSTRAP_PASSWORD
```

`--create-user NAME` 同样从 stdin 读取密码。命令拒绝覆盖已初始化的管理员，数据库迁移不会由正常启动自动执行。认证 token 只返回一次，数据库保存 hash；`Authorization`、`X-Emby-Authorization`、`X-Emby-Token`、`X-MediaBrowser-Token` 和 `api_key` 的兼容边界仍以目标 Emby 实测为准。

`live` 只确认进程响应；`ready` 在 `YUNOVA_HEALTH_TIMEOUT_MS`（默认 1000ms）内执行 `SELECT 1`，数据库不可用返回 503。`YUNOVA_DB_MAX_CONNECTIONS` 默认 4，允许 1–64；探针超时允许 50–10000ms。配置缺失/非法时退出码非零，日志不会输出 URL 或底层数据库错误。

## Compose（待真实 daemon 验证）

复制 `docs/deployment/env.example` 为未入库的 `.env`，设置随机数据库密码和与其一致、正确 URL 编码的 `DATABASE_URL`，再执行：

```bash
docker compose config --quiet
docker compose up --build --wait
curl -i http://127.0.0.1:8096/api/v1/health/live
curl -i http://127.0.0.1:8096/api/v1/health/ready
docker compose down
# 删除数据须显式执行 docker compose down --volumes
```

Compose 使用 PostgreSQL 18.7 与 Rust/Debian 镜像的 2026-12-21 manifest digest；digest 只锁定标签对应的多架构 manifest，目标平台实际拉取仍需 daemon/平台验证。PostgreSQL 命名卷挂载 `/var/lib/postgresql`，以适配官方 18 系列默认 `PGDATA` 层级。数据库健康后才启动服务，但服务本身仍处理运行时断连。迁移失败必须阻止部署并检查日志中的脱敏错误；不要让服务启动流程无条件执行迁移。升级只允许向前添加新的版本化迁移，不执行回滚或直接修改已应用 migration。测试数据库必须是独立实例，不能当作生产数据库使用。

当前环境 `docker compose config --quiet` 已通过；Docker daemon socket 权限拒绝，因此未执行镜像拉取、容器启动、arm64 构建或卷恢复测试，不能写成通过。

## 备份与恢复

PostgreSQL custom archive 备份和显式确认恢复入口见 [`backup-restore.md`](backup-restore.md)；Compose 提供 `backup` profile，可通过 `docker compose --profile backup run --rm backup` 运行一次性 `pg_dump`。备份命令需要受保护的 `YUNOVA_BACKUP_DIR`，恢复前必须核对目标 `DATABASE_URL`；媒体源目录不包含在数据库备份中。数据库归档和 `YUNOVA_CLOUD_CREDENTIAL_KEY` 都应进入部署方控制的加密存储。

## 健康探针

容器使用 `/usr/local/bin/yunova-server --healthcheck` 通过本机 TCP 请求 ready 端点，不解析任意外部地址，不跟随重定向。部署平台应将 live 与 ready 分开使用；数据库故障时不要让编排器因 live 失败重启服务。

## TMDB 元数据与 artwork

设置 `YUNOVA_TMDB_READ_ACCESS_TOKEN` 后，metadata worker 可通过 TMDB API 读取匹配结果；未设置时仅使用本地文件名提取结果。TMDB 返回的 poster/backdrop provider path 在作品详情中拼接到 TMDB image endpoint，并使用浏览器 lazy loading，不会下载图片到服务端缓存。使用前须按 TMDB 当前 terms/FAQ 完成署名和授权核对；商业产品需要先取得 TMDB 商业许可。该 provider 没有取代用户元数据锁定和管理员纠错入口。

## 多架构镜像

Buildx `linux/amd64,linux/arm64` OCI 构建和显式 registry 发布入口见 [`images.md`](images.md)。默认只输出本地 archive，不发布镜像；`--push` 另需交互确认。
