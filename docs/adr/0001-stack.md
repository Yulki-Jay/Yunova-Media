# ADR-0001：固定技术栈与首版依赖

- 状态：拟采纳；版本与兼容性需通过 YM-002 构建和真实 PostgreSQL 集成验证
- 日期：2026-12-21
- 需求：任务书第二章规定 Rust 异步服务、PostgreSQL 18 与单仓多端技术栈。

## 决策

- Linux 服务端使用 Rust **1.100.1** stable、2024 edition，`rust-toolchain.toml` 精确锁工具链，附 `rustfmt`、`clippy`。SQLx 0.9.1 MSRV 为 1.94，因此不能以 Rust 1.85 作为这套完整依赖的最低版本。
- 最小服务采用 Tokio **1.55.0**、Axum **0.8.9**、Tower **0.5.3**、Serde **1.0.230**；采用当前 Axum 的 `TcpListener`/`axum::serve`，不沿用旧版 `axum::Server`。
- 数据访问采用 SQLx **0.9.1**，为应用显式选择 Postgres、Tokio、TLS 与迁移特性。Cargo 版本范围不是完整锁定：提交 `Cargo.lock`，CI 使用 `--locked`。
- 数据库目标 PostgreSQL **18.7**，保留 18 主版本并更新 minor。容器实际使用的 tag、平台 manifest 和 digest 需在 YM-002 拉取/部署验证时记录；未验证 digest 时不得称为 digest 固定。
- Docker Compose 用 `docker compose` 与现代 Compose Specification；目标优先 Linux amd64/arm64。PostgreSQL 18 官方镜像默认 PGDATA 路径变更，挂载点须按所用精确镜像文档核验。
- 首版不引入 ORM、Redis、Kafka、搜索集群或无业务意义的 schema。先做真实健康检查和 PostgreSQL 连通性；业务模型按功能添加 SQLx 版本化迁移。

## 兼容性、许可证与证据

| 依赖/组件 | 固定参考版本 | 许可证/平台 | 依据 |
| --- | --- | --- | --- |
| Rust/Cargo/rustup | 1.100.1 | Rust MIT/Apache-2.0；Linux x86-64、后续目标平台分别构建 | [Rust 1.100.1 公告](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/)、[2024 Edition](https://doc.rust-lang.org/edition-guide/rust-2024/index.html) |
| Tokio | 1.55.0 | MIT；异步运行时 | [版本依赖与 MSRV](https://docs.rs/crate/tokio/1.55.0/source/Cargo.toml) |
| Axum | 0.8.9 | MIT；依赖 Tokio 1.44、Tower 0.5.2 | [版本依赖与 MSRV](https://docs.rs/crate/axum/0.8.9/source/Cargo.toml) |
| Tower | 0.5.3 | MIT；测试用 `util`/`oneshot` | [ServiceExt](https://docs.rs/tower/0.5.3/tower/trait.ServiceExt.html) |
| Serde | 1.0.230 | MIT OR Apache-2.0 | [官方 crate](https://docs.rs/serde/latest/serde/) |
| SQLx | 0.9.1 | MIT OR Apache-2.0；MSRV 1.94；显式 PostgreSQL/Tokio/TLS features | [Cargo.toml](https://docs.rs/crate/sqlx/0.9.1/source/Cargo.toml) |
| PostgreSQL | 18.7 | PostgreSQL License；自建/容器 Linux 目标 | [18 系列支持政策](https://www.postgresql.org/support/versioning/) |
| Docker Compose | CLI v5.7.0（本地观察） | Docker Compose License；执行环境须单独验证 daemon | [Compose 启动顺序](https://docs.docker.com/compose/how-tos/startup-order/) |

这些版本是 **2026-12-21** 的官方页面观察值，不是永久最新版声明。SQLx 与 PostgreSQL 18 的官方页面未给出本项目完整实测认证矩阵，须以 YM-002 真实连接/查询测试确认。各平台另需实际构建和设备验证。

## 构建与验证基线

项目 Rust 文件、工具链、依赖与真实命令将在 YM-002 交付时记录。目标检查：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`docker compose config --quiet` 与干净环境 Compose 启动/健康检查。不得将缺少 Docker daemon 的本地运行能力记为通过。

## 后果

统一锁定可复现的单节点 Rust 服务与 PostgreSQL 主库；显式管理连接池、任务并发和索引。锁定较新 Rust 工具链以满足 SQLx MSRV。容器镜像 digest、arm64 设备、部署恢复和播放平台均须另行实测。
