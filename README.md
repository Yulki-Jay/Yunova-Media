# Yunova Media

面向家庭与个人媒体库的多端影音系统。项目以 Emby Server API 行为兼容为协议基线，以 Cuvee 的多片源与跨设备体验为首要研究参考；目标技术栈和完整验收要求见 [开发任务书](docs/yunova-media.md)。

> **当前阶段：M0 项目基线。** 已有可运行的 Rust 健康服务、PostgreSQL 迁移与持久任务队列；尚未交付媒体播放器。文档中的后续场景是验收要求，不代表已实现。当前进度见 [状态表](docs/status.md)，逐项交付见 [功能记录](docs/features/)。

## 文档入口

- [产品需求摘要](docs/requirements.md) · [开发路线图](docs/roadmap.md)
- [Emby 目标版本与兼容清单](docs/api/emby/)
- [参考应用场景](docs/research/reference-apps.md) · [Cuvee / REA 调研](docs/research/cuvee.md)
- [架构决策](docs/adr/)
- [测试策略](docs/testing/)
- [当前交接记录](docs/handoff.md)

## 开发与验证

Rust 工具链由 `rust-toolchain.toml` 锁定。服务与迁移的使用方法见 [部署说明](docs/deployment/README.md)。已有 PostgreSQL 18 后：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 -I scripts/test_postgres.py --pg-bin /PostgreSQL18/bin
```

最后一条只操作它新建的临时数据库，运行迁移及所有显式数据库测试；不会连接已有数据库。详细检查入口见 [测试说明](docs/testing/README.md)。容器启动、多架构构建与目标 Emby 对照的缺口仍按功能记录保留。
