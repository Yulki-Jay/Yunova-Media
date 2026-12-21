# Emby Server 兼容基线

- 采集日期：2026-12-21
- 默认目标：**Emby Server 4.10.3.0 stable**；官方发布时间 **2026-12-04 15:34:27 UTC**。
- 官方最新 beta：4.11.0.27-beta（2026-12-18），不作为稳定兼容目标。
- 计划测试平台：Linux x86-64；实际安装包、内部构建信息、区域、功能开关、插件、授权条件及真实实例均**待配置/采集**。这里的版本来自官方发行元数据，不是本地运行证据。

## 证据与限制

| 来源 | 已核实的信息 | 不能据此推导 |
| --- | --- | --- |
| [官网下载页](https://emby.media/linux-server.html)、[官方 feed](https://emby.media/releases.json)、[解析脚本](https://emby.media/githubapi_1.js?v=2) | 官网使用 feed 动态选取下载版本，按 prerelease、beta/dev 区分发布类型 | 不能用搜索引擎旧下载页或最新 beta 代替稳定版 |
| [4.10.3.0 官方 release](https://github.com/MediaBrowser/Emby.Releases/releases/tag/4.10.3.0)、[latest API](https://api.github.com/repos/MediaBrowser/Emby.Releases/releases/latest) | tag 4.10.3.0、非 prerelease、精确发布时间 | 未安装服务器，不能称 API 行为已实测 |
| [REST 文档](https://dev.emby.media/doc/restapi/index.html) | 描述 HTTP、鉴权及 API Browser 入口 | 无明确目标版本绑定，不是全量操作清单 |
| [静态 Browser](https://swagger.emby.media/?staticview=true)、[公开规格 JSON](https://swagger.emby.media/openapi.json) | 规格声明 OpenAPI 3.0.1、info.version 4.1.1.0；当次调研为 356 paths、447 个 method-operation、201 schemas | 静态规格 Last-Modified 2020-06-08，不证明覆盖 4.10.3.0；YM-003 需保存快照/摘要并重新统计 |
| [WebSocket 文档](https://dev.emby.media/doc/restapi/Web-Socket.html) | WS/WSS、认证参数、MessageType/Data 信封、事件及远控命令 | 没有目标版本完整 schema 或实测时序，必须另建清单 |

## 对照方法

1. 固定目标平台安装包与可取得的官方校验值，记录实例配置与许可证；使用自有账号及可重置样例。
2. 从目标实例 Dashboard 打开交互式 API Browser，保存其实际规格入口和原始快照；不要假定某个未验证的 `/emby/openapi(.json)` 路径必然存在。
3. 比较公开静态清单与实例清单，纳入已确认客户端依赖、别名、格式/参数组合、事件和流媒体边界；未能判断的项目保留并标注待核实。
4. 在目标 Emby 与 Yunova 上运行同一组测试，区分静态规格覆盖、模拟验证、Yunova 本机验证、真实目标差分和真实客户端互通。

当前无真实 Emby 实例、无客户端互通结果、无完整兼容结论。公开静态规格仅作清单种子；不得把其 4.1.1.0 字段改写成目标 4.10.3.0 或据此缩小最终范围。
