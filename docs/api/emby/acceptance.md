# Emby 可重建验收报告

> 自动生成；执行 `python3 -I scripts/emby_contract.py rebuild` 重建，`python3 -I scripts/emby_contract.py check` 检查。不要手改生成文件。

- 采集日期：2026-12-21；来源：https://swagger.emby.media/openapi.json
- 本地实现记录：静态种子 447 项中 7 项有本地候选实现和 PostgreSQL 18.7 测试；
- 原始快照：[openapi-4.1.1.0.json](snapshots/openapi-4.1.1.0.json)；SHA256：`475716b917e1397a09c7be3c154fe84c7ada6770bde4603678b6275145d1988a`
- 种子：4.1.1.0，356 paths / 447 HTTP 操作。仅是静态清单数量。
- 目标：4.10.3.0；目标 HTTP、事件/命令、流媒体总数均未知，完整性未确认。
- 本地候选实现及测试：7 项；目标 Emby 目标版本实测通过 0，目标通过率不计算。
- WS：4 组待核对需求，实测通过 0，完整消息总数未知；流媒体：6 组待核对需求，实测通过 0，完整行为总数未知。组数不等同目标操作数。
- 兼容性验收：未通过 / 受阻；缺少目标实例差分、全量剩余操作实现与至少两款独立第三方客户端真实互通。
- 未运行目标契约、真实播放、性能或客户端测试；没有模拟通过率，也没有本次回归结论。
- 本报告只反映静态输入。工具本身的真实测试、基准与执行环境见 [YM-003](../../features/YM-003.md)。

## 复验与后续门禁

1. 在仓库根目录执行 `python3 -I scripts/test_emby_contract.py`，再执行 `python3 -I scripts/emby_contract.py check`。离线检查不会修改快照。
2. 用 `git log -1 --format=%H -- scripts/emby_contract.py docs/api/emby/manifest.json` 取得工具/报告对应提交；报告不写自引用 SHA，避免重建漂移。
3. 按 [基线](baseline.md) 从授权目标实例实际 API Browser 导出契约，记录平台/构建/授权/配置；不要假定路径。另开功能更新导入输入与目标差异。
4. 给逐项实现分配 YM、实现位置、正向/异常测试和脱敏证据；在目标与 Yunova 等价数据上差分，验证写入副作用、WS 时序和媒体边界。
5. 至少两款独立第三方客户端与自研客户端交叉验证；仅在目标完整清单全部实测通过、未解决差异为零时宣称完整兼容。
