# Yunova Media · Claude Code 项目规则

以完整兼容 Emby 为目标，优先复用现有接口，扩展 API 可按需并行开发。参见 [Emby 验收入口](docs/api/emby/README.md)、[六款应用场景表](docs/research/reference-apps.md)；可用 REA 在授权范围内研究 Cuvee，边界见 [调研记录](docs/research/cuvee.md)。

## 工作入口

- 用中文沟通和编写项目文档。首次开发先阅读 `docs/yunova-media.md` 全文，后续按任务查阅相关章节。保留现有仓库中有效的项目规则。
- 每次开始先检查分支、暂存区、工作区、远端、近期提交和现有构建命令。保护已有改动。阅读已有的 `docs/handoff.md`、`docs/status.md` 和相关功能记录，先核对实际状态再继续。
- 收到开发指令后持续推进可执行的任务。已有项目复用现有实现。空项目从任务台账、可运行服务、自动测试和真实播放开始。首次启动记录可复现的安装、构建、测试与运行命令。

## 产品和技术

- 以完整兼容目标版本的 Emby Server API 为基础，已有能力优先复用。自研扩展 API 可按需并行开发，使用独立的 `/api/v1`。全量验收衡量兼容程度，扩展进度按实际依赖安排。
- 以 Cuvee 为首要体验参考，结合 Emby、Jellyfin、Infuse、Netflix、Plex。可使用 [REA](https://github.com/morluto/rea) 在授权范围内分析 Cuvee 的互操作行为。记录可复核的脱敏证据，独立实现。
- Emby 基线、接口清单、实测矩阵、差异和报告放在 `docs/api/emby/`。参考应用场景放在 `docs/research/reference-apps.md`。未生成的文件在对应任务中创建。
- 技术栈按任务书第二章执行。服务端 Rust、Tokio、Axum、PostgreSQL、SQLx、FFmpeg。Web 采用 TypeScript 和 React，桌面采用 Qt 6 与 libmpv，Android 用 Kotlin 和 Media3，Apple 端用 Swift 与 AVPlayer。
- 优先优化大型片库浏览、中文检索、动态分类、云端片源和跨端续播。区分真实结果、模拟数据与待验证项。

## 每个功能的交付流程

1. 分配 YM 编号，明确范围、依赖、负责人和可复现的验收场景。检查现有任务避免重复开发。
2. 实现功能并补齐测试，在 `docs/features/YM-编号.md` 同步记录使用方法、验证命令、真实结果和限制。执行相关构建、测试和回归。
3. 检查暂存差异。每个功能点独立提交，代码、测试和文档一起进入同一个 commit。例如 `feat(player): [YM-042] 支持跨设备续播`。
4. 每次 commit 后立即向已确认的项目开发远端推送对应分支，核验远端包含该 SHA。保护其他人的提交和敏感信息。远端缺失或权限受限时，按任务书记录待推送状态并处理恢复。生产发布另行授权。
5. 汇报编号、提交、远端分支、核验结果、测试和文档路径。交接前更新进度及遗留阻塞，核对各 worktree 和未集成分支。

## 并行协作

- 主会话协调架构、契约、公共文件、任务拆分、审查和最终集成。使用 `yunova-research` 进行调研、`yunova-implement` 并行开发、`yunova-review` 独立复核。
- 每次委派传递 YM 编号、基准 SHA、读取路径、可写范围、验证标准和产出。并行写入使用独立 Git worktree 和分支。新仓库先建立可用的初始提交。环境未提供隔离时，主会话串行写入。
- 同一功能只由一个负责人提交。先审查实际 diff 和测试结果，再集成、回归、推送并核验。具体规则以任务书第一章为准。
