# 测试策略与记录

- 每项 YM 功能在 [`docs/features/`](../features/) 记录可复现的场景、命令、真实结果、环境和未验证项。
- Emby 契约按目标版本清单逐项验证；静态文档解析、模拟响应和真实实例联调分别计数。
- 多端构建/播放、性能与云端源验证按硬件、系统、数据集、网络和样本数分开记录。
- 不存在的测试环境或不可用设备记作阻塞/待验证，不能以计划替代结果。

## 已有可复现入口

```sh
python3 -I scripts/project_docs.py --check --base 25f9558d01acb57bd2a40a74993259c9bbeddcee
python3 -I scripts/test_project_tools.py
python3 -I scripts/test_emby_contract.py
python3 -I scripts/emby_contract.py check
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 -I scripts/test_postgres.py --pg-bin /PostgreSQL18/bin
python3 -I scripts/smoke_server.py --pg-bin /PostgreSQL18/bin
```

`test_postgres.py` 构建当前服务，建立 loopback 上的独立认证 PostgreSQL 18，执行两次迁移并以 `--ignored --test-threads=1` 运行数据库测试。测试会清理队列表，只能使用专用临时集群；默认 `cargo test` 中的 ignored 不算实测通过。`smoke_server.py` 驱动真实 socket、数据库停启、容器探针和信号退出，是独立于路由单测的进程级证据。

CI 将文档、Rust 和一次性 PostgreSQL 服务分为三个 job；通过仅表示该提交和该运行环境已验证，不代表本机 Docker daemon 或所有客户端可用。
