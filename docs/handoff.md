# 交接记录

## 当前基线

- 日期：2026-12-21
- 阶段：M0；YM-001 已通过，YM-003 静态清单工具已通过，YM-009 本地门禁修复已通过，YM-002 仍因容器 daemon 未验证而保持开发中；YM-004 迁移与持久任务队列已通过本地/真实 PostgreSQL 测试。初始仓库仅含 `CLAUDE.md` 与 `docs/yunova-media.md`，现已增加可运行 Rust 服务、Emby 清单工具和工程检查。
- 当前 YM：YM-010（Rust/真实数据库回归门禁）；YM-005 身份基础在独立功能工作区实施，随后推进扫描、Web 真播放与续播。
- Emby：目标 4.10.3.0；公开静态规格 4.1.1.0 仅作 YM-003 清单种子，仍无真实目标实例，不把静态文档视作目标服务器实测。
- 环境：Rust 1.100.1 与独立 PostgreSQL 18.7 已验证；Docker CLI/Compose 存在但 daemon socket 权限拒绝，容器启动和卷恢复待验证。

## Git

初始提交：`25f9558`（`init`）；YM-001 本地提交：`cb8ed9641a02a1cf484a2ec5cbf5b6906ceb9760`。YM-001 推送曾被 GitHub 拒绝：OAuth token 缺少 `workflow` scope，不能新增 `.github/workflows/check.yml`；未切换凭据、删工作流或强推。当前开发分支/提交在交接时单独记录；每次后续提交核对远端 SHA，生产发布不在授权范围内。

## 下一步

YM-002 已在本地通过 fmt、clippy、单元/路由测试、独立 PostgreSQL 18.7 smoke（停库/恢复/退出/脱敏）和 Compose 配置解析；容器 daemon 恢复前保留容器部署为待验证。YM-003 已集成并通过 17 项静态契约测试。YM-004 已在独立 PostgreSQL 18.7 上通过 4 项任务队列集成测试及 YM-002 ready 测试；`sqlx::migrate!` 和 `_sqlx_migrations` 已真实验证。YM-009 已通过 15 项工程工具测试，锚点和 PR 检查修复待 GitHub Actions 云端运行验证。YM-004 已集成至 `81415db0814e78206c2bd04ad2132a0a1815caec` 并核验远端；旧文档 CI run `50772726370` 成功。YM-010 新增 Rust/数据库云端 job 待推送后核验。继续按依赖实现 M1，不因真实 Emby 或其他平台设备缺失而停止可执行开发。
