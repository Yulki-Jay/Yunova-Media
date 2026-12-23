# 交接记录

## 当前基线

- 日期：2026-12-21
- 阶段：M0；YM-001 已通过，YM-003 静态清单工具已通过，YM-009 本地门禁修复已通过，YM-002 仍因容器 daemon 未验证而保持开发中；YM-004 迁移与持久任务队列已通过本地/真实 PostgreSQL 测试；YM-005 本地身份基础已实现，目标 Emby 互通待验证。初始仓库仅含 `CLAUDE.md` 与 `docs/yunova-media.md`，现已增加可运行 Rust 服务、Emby 清单工具和工程检查。
- 当前 YM：YM-008 已集成 session-order progress、短期 stream grant、持久 media probe、PlaybackInfo 与 Emby check-in/PlayedItems 候选；YM-006/012 已集成本地 scan 和 Probe workers；YM-011 已接入 Web 登录、分页片库/详情/版本选择、扫描状态、受控 video route 与进度/续播 API。M1 真正浏览器起播/seek/字幕和 Emby 4.10.3.0 差分仍未验证。
- Emby：目标 4.10.3.0；公开静态规格 4.1.1.0 仅作 YM-003 清单种子，仍无真实目标实例，不把静态文档视作目标服务器实测。
- 环境：Rust 1.100.1 与独立 PostgreSQL 18.7 已验证；Docker CLI/Compose 存在但 daemon socket 权限拒绝，容器启动和卷恢复待验证；pnpm/Corepack 不可用；Chromium/Playwright runtime 已存在；真实浏览器 smoke 已具备可选脚本，但必须提供 disposable loopback DB、授权媒体样片和 FFprobe 配置。一次本地 smoke 因临时数据库进程在重跑时不可用而未形成通过证据，真实浏览器起播/seek/续播仍待验证。

## Git

初始提交：`25f9558`（`init`）；YM-001 本地提交：`cb8ed9641a02a1cf484a2ec5cbf5b6906ceb9760`。YM-001 推送曾被 GitHub 拒绝：OAuth token 缺少 `workflow` scope，不能新增 `.github/workflows/check.yml`；未切换凭据、删工作流或强推。当前开发分支/提交在交接时单独记录；每次后续提交核对远端 SHA，生产发布不在授权范围内。

## 下一步

YM-002 已在本地通过 fmt、clippy、单元/路由测试、独立 PostgreSQL 18.7 smoke（停库/恢复/退出/脱敏）和 Compose 配置解析；容器 daemon 恢复前保留容器部署为待验证。YM-006/012 PostgreSQL 18.7 集成覆盖初扫/字幕/视频、删除标 missing、symlink 排除、root offline 不标 missing、按 kind 领取、attempt fencing 和失败恢复；扫描 API 只在事务中登记 scan run/task，由主服务 workers 处理本地扫描和持久 Probe。YM-008 另有 PlaybackInfo candidate 和 codec-gated direct play metadata。YM-003 已集成并通过 17 项静态契约测试。YM-004 已在独立 PostgreSQL 18.7 上通过 4 项任务队列集成测试及 YM-002 ready 测试；`sqlx::migrate!` 和 `_sqlx_migrations` 已真实验证。YM-009 已通过 15 项工程工具测试，锚点和 PR 检查修复待 GitHub Actions 云端运行验证。YM-004 已集成至 `81415db0814e78206c2bd04ad2132a0a1815caec` 并核验远端；旧文档 CI run `50772726370` 成功。YM-010 云端 run `50776633778`（head `b59138d`）文档、Rust 和数据库 job 全部成功。YM-005 首次 CI run `50777195462` 因功能记录状态字段带附加文案未通过；已在提交 `940da71e1d0e611edc9d52551a346537f1177682` 修复，本地文档工具测试通过且云端文档 job `50778800969` 成功。YM-005 对应代码在 `663658ebb3b28bffa3674bfb607c38cfc55f84f1`（状态修复后的分支头 `940da71e...`），真实 PG18.7 auth 2/2、task queue 4/4、readiness 1/1 和 HTTP discovery/login/protected read/logout/revoked-token 401 已在本地专用临时实例验证；目标 Emby 和第三方客户端仍未测。集成后需运行完整云端 CI、再开始 YM-006。

### YM-008 当前增量（2026-12-21）

- Emby `PlaybackInfo` 的 `PlaySessionId` 使用 opaque wire id 到 Yunova session 的 server/user/device scoped 映射；`SessionId` 不被当作 playback session UUID。仅 PlaybackInfo `IsPlayback` 请求建立会话，GET 要求显式且只能是当前认证用户的 `UserId`。
- `Sessions/Playing`, `Progress`, `Ping`, `Stopped` 与 `PlayedItems`/Unplayed 接口已实现候选路径，完成同一事务的进度、会话、已看与 grant revoke 写入；新 migration 为 `0009_emby_playback_checkins.sql`。
- 新增 PostgreSQL 集成测试覆盖 Playing/Progress/Ping/Stopped、PlayedItems/Unplayed、跨用户/跨设备 alias 隔离、未知 alias/source 拒绝和 stop revoke。专用 PostgreSQL 18.7 完整忽略测试通过：auth 2、readiness 1、media 2、playback 2、check-in 1、PlaybackInfo 1、task queue 5。Rust fmt/clippy/test 与项目工具/Emby contract 静态测试也通过。
- Emby matrix 通过 `docs/api/emby/implementations.json` 记录 8 项本地候选证据；状态仍为“候选实现（目标版本待核验）”，不表示目标 4.10.3.0 实测或兼容通过。其余操作仍照实记录未实现。

### YM-011 Web 增量（2026-12-21）

- Catalog 已使用 `StartIndex/Limit` 分页、中文搜索、总数/页码和可恢复错误；作品详情展示服务端版本并禁用 missing 版本、可选择 available 视频版本；Web 已接入 M3 动态栏目创建/列出/删除的基础编辑器；搜索、上一页/下一页 query key 包含当前 token。退出会清 Query cache 并卸载旧 Dashboard。
- 作品卡片打开 `/api/v1/media/items/{id}` 详情，按实际 `media_versions` 提供 source-relative video 版本、大小、probe status 和 missing 状态；只有 available 视频可启播。subtitle 文件独立索引，尚未自动关联 item，因此当前详情不擅自显示字幕版本/声称可切字幕。
- 播放进度请求串行化以保持 sequence 有序；显式关闭发送 terminal `stopped` check-in 并等待结果，失败时 stop endpoint 兜底；会话创建 race 在卸载后会停止迟到会话。浏览器起播、真实 seek 和字幕仍未验证。
- 验证：`npm --workspace apps/web test` 7/7、严格 TypeScript/Vite build 通过；`project_docs.py --check --base origin/main` 通过。

### M3 开发起步（2026-12-22）

- 已在 `media` 模块增加自研动态集合持久模型和 API：管理员创建/列出集合，按认证用户返回集合条目；定义 JSONB 支持年份、评分、未看完、标题排除、HDR、国家、语言和类型数组规则；集合 API 已支持分页、总数、更新和删除，尚未接入 Web 编辑界面。
- 这是 M3 的研发起步，不是 M3 完成；Google Drive/WebDAV、动态分类完整规则、跨源聚合、自动刮削和权限矩阵仍待实现。STRM 已在扫描器内完成受限 HTTP/HTTPS reference URI 索引，并通过播放授权链路支持远端 Range 流式转发；Google Drive 已增加 OAuth authorization URL、state 校验 callback、client secret/refresh token 加密、refresh token 刷新和 changes page token 分页接线；Drive 初次全量 files.list 和 changes 事件已开始写入媒体源/条目/版本，删除事件保存 tombstone；Drive 版本已接入授权流式播放和 Range，并增加持久 `media.drive.sync` worker 与成功后的后续调度；动态集合已补充 any/all/not、演员等组合规则和 Web 编辑字段；完整远端版本选择和自动刮削仍待实现。

### M3 云端连接管理起步（2026-12-22）

- 新增 `media_source_connections` forward-only schema 和 `/api/v1/media/connections` 管理 API，支持安全登记 `webdav`、`google_drive`、`strm` 三类连接配置、状态和受限 endpoint/config 字段；敏感 credential 不下发、不放入 URL，WebDAV 已增加连接挂载、持久 `media.scan` 远端目录递归、`media_versions` 写入/missing 维护，以及播放授权后的 Range 流式转发；PROPFIND 使用 quick-xml Reader、拒绝 DTD、限制 1 MiB 响应/1000 条目/64 层目录，并校验 href 不跨源。WebDAV credential 已改为 XChaCha20-Poly1305 密文存储，部署需提供 `YUNOVA_CLOUD_CREDENTIAL_KEY`；Google Drive 文件写入媒体索引和自动刮削仍待实现。


### M1 字幕关联增量（2026-12-22）

- 本地扫描对同目录且基础文件名一致的 `srt/ass/ssa/vtt` 外挂字幕保守关联到视频 item；不满足明确规则时保持 `item_id` 为空，避免模糊匹配泄露/错配。


### M5 观测基础增量（2026-12-22）

- 服务端 AppState 增加低基数 Prometheus 文本端点 `/api/v1/metrics`，提供请求、失败和流量计数骨架；HTTP router 接入结构化 tracing span（method/path），未引入用户、片名等高基数标签。


### M3 跨源媒体模型增量（2026-12-22）

- 增加 `normalized_title`、metadata provenance 和 `media_item_aliases` 迁移，为跨源同片合并和刮削锁定提供持久边界；本地扫描已写入 filename 规范化标题，实际自动合并策略仍保持保守。


### M3 元数据 worker 增量（2026-12-22）

- 新增 `media.metadata` durable worker：扫描新作品后排入任务，按 lease/attempt fencing 写入 `normalized_title`；`metadata_locked` 条目不被自动覆盖，为后续刮削和用户纠错提供锁定边界。


### M3 元数据纠错 UI 增量（2026-12-22）

- Web 作品详情新增管理员元数据纠错入口，可修改标题、年份、评分、类型、演员并锁定；后端 PUT 校验边界并写 `metadata_source=user`，锁定字段阻止 metadata worker 自动覆盖。


### M3 TMDB 元数据 provider 起步（2026-12-22）

- `media.metadata` worker 在设置 `YUNOVA_TMDB_READ_ACCESS_TOKEN` 时调用 TMDB movie search 和 credits；仅对规范化标题完全相同且唯一、release year 一致的候选写入评分/年份/演员/原名 alias；无 API token 时保留本地 filename metadata 流程，`metadata_locked` 记录跳过 provider 写入。
- TMDB 归属声明/Logo 及商业使用许可要求见 TMDB 官方 FAQ；不得在未完成许可确认时将该 provider 描述为商业部署可直接使用。海报缓存、language/country/genre ID 到产品模型映射、更多 provider/fallback 和人工合并 UI 仍待实现。

- Web 作品详情现可提交 `POST /api/v1/media/items/{id}/metadata/refresh` durable task，支持对已锁定作品显式触发 provider 重匹配；自动 worker 仍尊重锁定值。TMDB provider 仅精确唯一匹配和年份一致时自动应用，并遵守 `YUNOVA_TMDB_READ_ACCESS_TOKEN` 配置边界。


### M5 备份恢复研发起步（2026-12-22）

- 新增 `scripts/yunova-db-backup dump|restore`：使用 pg_dump/pg_restore custom archive，限制目录/文件权限，恢复需显式确认；增加 `docs/deployment/backup-restore.md`。尚未进行真实生产或 Docker 命名卷恢复演练，RPO/RTO 不作承诺。
- TMDB artwork 详情 URL 现在指向 server-authenticated `/api/v1/media/items/{id}/artwork/{kind}` 代理，由服务端固定 image host 和尺寸、限制响应大小与 MIME，再做 browser lazy-load；provider path 不直接暴露为第三方可追踪链接。

- M5 新增 `scripts/yunova-image-build` 和 `docs/deployment/images.md`，提供 amd64/arm64 OCI 构建及显式发布确认；当前 Docker socket 权限不足，未执行构建/发布。

- 元数据匹配现在优先使用 TMDB 原名和已存语言 hint；TMDB image path 通过登录态 Emby `/Items/{Id}/Images/{Type}/{Index}` 兼容路由和私有 Yunova artwork route 代理，仍未建设媒体缓存或完整 Emby image parameter 对照。


### M2 Emby 媒体读取候选（2026-12-22）

- 新增 `GET /Items`、`GET /Items/Counts`、`GET /Items/{Id}` 候选 adapter：基于 server/user 隔离的已索引 video items 输出 Emby PascalCase DTO、分页、基本 Movie/search/year/played/favorite filters 与 counts；父级/季集树、全部 filters 和真实 4.10.3.0 行为仍待接续实现/核验。


### M2 UserData 读取与 WebSocket 命令（2026-12-23）

- YM-017 新增 `emby_remote_commands` 持久队列与 session/device/user/server 复合外键，不修改既有 playback session 单槽字段。远控 command、named command、message、play、playstate、system 现按静态 Emby envelope 持久入队并只对目标 session WebSocket claim/推送；最多 60 秒未送达过期、连接 delivery lease 可恢复；已送达/过期记录一天后按有界批次清理。
- WebSocket query `deviceId` 必须匹配当前已认证 token/session 绑定设备；普通用户仅能控制自己的 session，server 内管理员可遥控本 server 的其他活动 session（控制用户需匹配目标 session）。Capabilities 写当前设备且字段限幅，收藏、已看和播放结束状态在事务内登记 UserDataChanged 事件到当前用户活动 session，未知入站消息忽略，每次命令 claim 都复核令牌/session 状态。Emby 官方文档没有 ack/correlation 协议，本地 `sent` 仅代表 socket send 成功，断线边界可能重复投递，未宣称客户端执行成功。
- 已执行 `cargo fmt --all`、`cargo check --workspace --locked`、`git diff --check`；编译通过。按本轮研发优先要求未运行全量测试。数据库迁移实跑、HTTP/WS 集成、实际客户端和目标 Emby 4.10.3.0 均待后续统一验证。功能记录见 [YM-017](features/YM-017.md)。


### M2 Emby UserData 读取（2026-12-23）

- YM-018 新增 `GET /Users/{UserId}/Items/{Id}` 候选适配器，按认证用户读取共享 item metadata 与自己的 favorite/watched/resume 数据；复用 `user_favorites`、`user_item_data`、`playback_progress`，无新 migration。目标 Emby 4.10.3.0 响应/ID 类型仍待真实实例核验。


### M2 收藏 UserData 响应（2026-12-23）

- YM-019 让 `POST/DELETE /Users/{UserId}/FavoriteItems/{Id}` 返回 `UserItemDataDto`，沿用既有收藏/观看/续播数据，并将收藏变化的 `UserDataChanged` 与收藏事务一并登记。目标 Emby response 差分尚未跑。


### M2 Items UserData 列表修正（2026-12-23）

- YM-020 修复 `GET /Items` 将 query filter 值错误复制给每个 item 的问题，并让 `/Items/Counts` 复用列表的 title/type/Ids/favorite/played/year 条件，`IsFavorite=false` 不再与省略过滤混淆。列表实际 per-user `UserData.IsFavorite`/`Played` 来自同批 SQL；真实 HTTP 组合和目标实例仍待后续验证。


### M2 Emby Resume 列表（2026-12-23）

- YM-021 新增 `GET /Users/{UserId}/Items/Resume` 候选适配器，从当前用户 `playback_progress` 选取未完成且有续播位置的 online/available video，按分页返回 BaseItemDto/UserData；Min/MaxResumePct 和常见 item filters 已接线，完整目标参数与真实实例待回归。


### M2 Resume list 接线（2026-12-23）

- YM-021 的 `GET /Users/{UserId}/Items/Resume` 从当前用户 `playback_progress` 返回尚未完成、position > 0 的可用影片，采用 window count 做批量分页；支持基础 item types、Ids、favorite/played 和 `MinResumePct`/`MaxResumePct`，未实测 Emby 目标版本完整筛选语义。


### M2 Emby Latest 列表（2026-12-23）

- YM-022 新增 `GET /Users/{UserId}/Items/Latest` 候选路由，按 server/user 和在线可用视频获取最新 distinct items，接入 Limit、类型和 watched filters 与 EnableUserData；父级 folder hierarchy 仍缺失，所有真实 HTTP/Emby 验证待统一执行。


### M2 Emby filter facets（2026-12-23）

- YM-023 新增 `/Items/Filters`、`/Items/Filters2`，基于当前用户有权看的在线可用影片聚合 Genres/Years 和 Tags 候选；官方 ratings、studios 与 parent hierarchy 当前 schema 无法真实提供，genre NameLongIdPair Id、Tags 来源也须目标实例复核。
