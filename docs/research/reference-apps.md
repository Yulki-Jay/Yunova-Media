# 参考应用与验收场景登记

本表记录项目要观察和验证的场景；不是对第三方应用当前行为或 Yunova 功能完成情况的声明。没有可复核的一手证据时注明待验证。调研遵守许可、访问控制和隐私边界，界面与品牌独立实现。

| 应用 | 官方/主要来源 | 研究范围与 Yunova 验收场景 | 采用/舍弃理由 | 关联 YM | 证据状态 |
| --- | --- | --- | --- | --- | --- |
| Cuvee | [官方产品页](https://cuvee.io/zh/#download) | 添加本地及云端片源、同作品多版本、选源、连播预缓冲、暂停后跨设备续播及失败恢复；测操作步数、首帧与接力误差 | 首要体验参考；只独立实现可公开观察且满足自身需求的行为 | YM-001；后续 YM-006/008 | 已归档公开声明及下载标识 1.0.3-b24，见 cuvee.md；交互未实测 |
| Emby | [官方 REST 文档](https://dev.emby.media/doc/restapi/index.html)、[WebSocket 文档](https://dev.emby.media/doc/restapi/Web-Socket.html)、[静态 API Browser](https://swagger.emby.media/?staticview=true) | 锁定 Server 版本；逐项比对路径、请求/响应、权限、状态副作用、事件及真实客户端播放 | 唯一协议兼容基线；不能用体验参考替代接口证据 | YM-001、YM-003 | 稳定版 4.10.3.0、静态规格 4.1.1.0；来源见 Emby baseline；实例待配备 |
| Jellyfin | [Server](https://github.com/jellyfin/jellyfin)、[Web](https://github.com/jellyfin/jellyfin-web) | 追踪扫描、元数据匹配、列表查询、播放协商；同一媒体集验证初扫/增量/改名/删除 | 可读开源实现用于方案比较；自身 API 不替代 Emby 目标行为 | 后续 YM | 版本化源码审阅待开展，未声称实测 |
| Infuse | [官方产品页](https://firecore.com/infuse) | 海报墙、详情、多版本、音轨/字幕偏好、下一集、返回列表焦点 | Apple 播放交互参考；仅采用适合目标设备的独立方案 | 后续客户端 YM | 官方页面可查；设备交互待验证 |
| Netflix | [官方产品页](https://www.netflix.com/) | 首页栏目、选季选集、遥控器方向/确认/返回、自动连播设置与焦点恢复 | 大屏内容组织参考，不接入其账号、内容或私有协议 | 后续客户端 YM | 场景为验收要求，交互实测待记录 |
| Plex | [官方产品页](https://www.plex.tv/) | 可组合筛选，保存动态栏目；新入库、观看状态、用户权限变化后更新结果 | 动态分类及个人化参考，不接入其服务 | 后续分类 YM | 场景为验收要求；版本化实测待记录 |

Cuvee 与 REA 的证据边界及复现实验记录见 [`cuvee.md`](cuvee.md)。每个完成的功能应在其独立文档中引用相关行，追加本项目真实差异、命令、环境和结果。
