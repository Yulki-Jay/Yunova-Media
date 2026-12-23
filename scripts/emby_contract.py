#!/usr/bin/env python3
"""离线导入公开 Emby OpenAPI 种子；只生成静态记录，不发网络请求。"""
import argparse
import datetime
import hashlib
import json
import math
from pathlib import Path
import re
import sys

MAX_BYTES = 16 * 1024 * 1024
METHODS = frozenset(('get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace'))
ROOT = Path(__file__).resolve().parents[1] / 'docs/api/emby'
GENERATED = ('manifest.json', 'matrix.md', 'differences.md', 'acceptance.md')


def unique_object(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f'重复 JSON 键（含 method/path）: {key}')
        obj[key] = value
    return obj


def reject_constant(value):
    raise ValueError(f'非标准 JSON 数值: {value}')


def load_json(path):
    with path.open('rb') as handle:
        raw = handle.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError('JSON 超过 16 MiB 限制')
    try:
        value = json.loads(raw.decode('utf-8'), object_pairs_hook=unique_object,
                           parse_constant=reject_constant)
    except (UnicodeError, RecursionError, json.JSONDecodeError) as exc:
        raise ValueError(f'不可信 JSON 无法解析: {exc}') from exc
    if not isinstance(value, dict):
        raise ValueError('JSON 根必须是对象')
    stack = [(value, 0)]
    while stack:
        node, depth = stack.pop()
        if depth > 64:
            raise ValueError('JSON 嵌套超过 64 层限制')
        if isinstance(node, dict):
            stack.extend((child, depth + 1) for child in node.values())
        elif isinstance(node, list):
            stack.extend((child, depth + 1) for child in node)
        elif isinstance(node, float) and not math.isfinite(node):
            raise ValueError('非有限 JSON 数值')
    return value, raw


def refs_in(value):
    refs = set()
    def walk(node):
        if isinstance(node, dict):
            ref = node.get('$ref')
            if ref is not None:
                if not isinstance(ref, str):
                    raise ValueError('$ref 必须是字符串')
                refs.add(ref)
            for item in node.values():
                walk(item)
        elif isinstance(node, list):
            for item in node:
                walk(item)
    walk(value)
    return sorted(refs)


def boundary(key, subject, direction):
    return {'key': key, 'subject': subject, 'direction': direction,
            'status': '未实现', 'verification': '待目标实例核对',
            'evidence': None, 'complete': False, 'ym': None,
            'implementation': None, 'positive_test': None,
            'negative_test': None, 'environment': None}


def inventory(spec, source):
    if spec.get('openapi') not in ('3.0.0', '3.0.1', '3.0.2', '3.0.3'):
        raise ValueError('仅支持 OpenAPI 3.0.x，不能静默误读其他格式')
    if not isinstance(spec.get('info'), dict) or not spec['info'].get('version'):
        raise ValueError('缺少 info.version')
    paths = spec.get('paths')
    if not isinstance(paths, dict) or not paths:
        raise ValueError('paths 必须是非空对象')
    operations, ignored = {}, []
    for path, item in sorted(paths.items()):
        if not path.startswith('/') or not isinstance(item, dict):
            raise ValueError('路径必须以 / 开头且 Path Item 必须是对象')
        for method, operation in sorted(item.items()):
            if method not in METHODS:
                if method.lower() in METHODS:
                    raise ValueError(f'HTTP 方法必须小写: {method} {path}')
                ignored.append({'path': path, 'field': method})
                continue
            if not isinstance(operation, dict):
                raise ValueError(f'Operation 必须是对象: {method} {path}')
            key = f'{method.upper()} {path}'
            if key in operations:
                raise ValueError(f'重复 method/path: {key}')
            for parameters in (item.get('parameters', []), operation.get('parameters', [])):
                if not isinstance(parameters, list) or any(not isinstance(p, dict) for p in parameters):
                    raise ValueError(f'parameters 必须是对象数组: {key}')
            responses = operation.get('responses', {})
            if not isinstance(responses, dict) or any(not isinstance(r, dict) for r in responses.values()):
                raise ValueError(f'responses 必须是对象映射: {key}')
            body = operation.get('requestBody', {})
            if not isinstance(body, dict):
                raise ValueError(f'requestBody 必须是对象: {key}')
            gaps = []
            for field in ('operationId', 'summary', 'responses'):
                if not operation.get(field):
                    gaps.append(f'缺少 {field}')
            formats = set()
            for response in [body, *responses.values()]:
                content = response.get('content', {})
                if not isinstance(content, dict):
                    raise ValueError(f'content 必须是对象: {key}')
                formats.update(content)
            if not formats:
                gaps.append('未声明媒体类型（不推定 JSON 或无响应体）')
            if any('$ref' in r for r in responses.values()) or '$ref' in body:
                gaps.append('引用的响应/请求体须结合 components 核对；不自动展开')
            shared = {k: v for k, v in item.items() if k not in METHODS}
            if '$ref' in shared:
                gaps.append('Path Item 引用未展开，不能视为完整操作清单')
            operations[key] = {
                'method': method.upper(), 'path': path,
                'operationId': operation.get('operationId'),
                'formats': sorted(formats), 'source_operation': operation,
                'source_path_item': shared,
                'schema_refs': refs_in([shared, operation]),
                'documentation_gaps': gaps, 'status': '未实现',
                'ym': None, 'implementation': None, 'positive_test': None,
                'negative_test': None, 'environment': None, 'evidence': None,
                'conditions': '静态种子；权限、授权、插件、平台及参数组合待目标实例核对'}
    if not operations:
        raise ValueError('没有 HTTP 操作，不能生成空成功报告')
    ws = [boundary('WS-CONNECT', '连接、认证、订阅与重连', '双向'),
          boundary('WS-ENVELOPE', 'MessageType/Data 信封与错误处理', '双向'),
          boundary('WS-EVENTS', 'UserDataChanged 用户数据事件；库结构事件待实现', '服务端→客户端'),
          boundary('WS-COMMANDS', '播放与遥控命令（命令枚举未知）', '服务端→客户端')]
    ws[0].update({'status': '候选实现（目标版本待核验）', 'ym': 'YM-017',
                  'implementation': 'crates/yunova-server/src/emby_ws.rs::upgrade',
                  'positive_test': 'cargo check 通过；WebSocket session/device/token 绑定代码已实现',
                  'negative_test': '拒绝 deviceId/token/session 不匹配；集成场景待验证',
                  'environment': '编译检查；未连接目标 Emby',
                  'evidence': 'query api_key 与 deviceId 绑定当前登录 session；不代表真实客户端互通'})
    ws[1].update({'status': '候选实现（目标版本待核验）', 'ym': 'YM-017',
                  'implementation': 'crates/yunova-server/src/emby_ws.rs::Envelope',
                  'positive_test': 'MessageType/Data PascalCase JSON envelope 编译通过；实际帧待验证',
                  'negative_test': '消息大小上限 16 KiB；格式/帧异常断开',
                  'environment': '编译检查；未连接目标 Emby',
                  'evidence': '只按公开 WebSocket 文档实现 server-to-client envelope；完整事件枚举未知'})
    ws[2].update({'status': '候选实现（目标版本待核验）', 'ym': 'YM-017',
                  'implementation': 'crates/yunova-server/src/emby_ws.rs::user_data_changed_event',
                  'positive_test': 'UserDataChanged payload is derived from current user state; integration pending',
                  'negative_test': 'event fanout targets only active authenticated sessions; integration pending',
                  'environment': '编译检查；未连接目标 Emby',
                  'evidence': 'favorites, watched state, and completed playback enqueue per-session UserDataChanged; library events remain unimplemented'})
    ws[3].update({'status': '候选实现（目标版本待核验）', 'ym': 'YM-017',
                  'implementation': 'crates/yunova-server/src/playback/checkin.rs::enqueue_remote_command',
                  'positive_test': 'Emby remote command/play/playstate HTTP handlers compile; no integration run',
                  'negative_test': 'session/server/user/device scoping and capability checks in place; integration pending',
                  'environment': '编译检查；未连接目标 Emby',
                  'evidence': 'Play/Playstate/GeneralCommand are server-to-client; no ack/correlation protocol defined in public doc'})
    streaming = [boundary(key, text, 'HTTP 媒体传输') for key, text in (
        ('MEDIA-RANGE', 'Range/206/416、拖动与缓存头'),
        ('MEDIA-DIRECT', '直放、HEAD、Content-Type 与连接取消'),
        ('MEDIA-REMUX', '重封装与音轨选择'),
        ('MEDIA-TRANSCODE', '转码协商、失败回退与停止清理'),
        ('MEDIA-HLS', 'HLS 清单、分片、鉴权与时序'),
        ('MEDIA-SUBTITLE', '字幕格式、时间戳、切换与编码'))]
    return {'schema_version': 1, 'source': source, 'openapi': spec['openapi'],
            'seed_version': spec['info']['version'], 'target_version': source['target_version'],
            'target_total': None, 'target_complete': False,
            'seed_path_count': len(paths), 'seed_http_count': len(operations),
            'operations': operations, 'components': spec.get('components', {}),
            'ignored_path_fields': ignored,
            'aliases': {'confirmed': [], 'complete': False, 'note': '前缀、别名、格式变体与参数组合待目标实例确认；不从路径猜测等价性'},
            'websocket': {'source': 'https://dev.emby.media/doc/restapi/Web-Socket.html',
                          'complete': False, 'items': ws},
            'streaming': {'complete': False, 'items': streaming},
            'unresolved_refs': refs_in(spec)}


def cell(value):
    # 上游文本只作为表格文本，防止换行/HTML/管线注入。
    return str(value).replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;').replace('|', '&#124;').replace('\r', ' ').replace('\n', ' ').replace('`', '&#96;')


def render(spec, source, implementations=None):
    m = inventory(spec, source)
    implementations = implementations or {}
    websocket_keys = {'WS-CONNECT', 'WS-ENVELOPE', 'WS-EVENTS', 'WS-COMMANDS'}
    for key, record in implementations.items():
        if key in websocket_keys:
            continue
        if key not in m['operations']:
            raise ValueError(f'实现记录引用未知 HTTP 操作: {key}')
        if not isinstance(record, dict) or record.get('status') != '候选实现（目标版本待核验）':
            raise ValueError(f'实现记录状态无效: {key}')
        required = ('ym', 'implementation', 'positive_test', 'negative_test', 'environment', 'evidence')
        if any(not isinstance(record.get(field), str) or not record[field].strip() for field in required):
            raise ValueError(f'实现记录缺少有效证据字段: {key}')
        m['operations'][key].update(record)
    for index, key in enumerate(('WS-CONNECT', 'WS-ENVELOPE', 'WS-EVENTS', 'WS-COMMANDS')):
        record = implementations.get(key)
        if record is None:
            continue
        if not isinstance(record, dict) or record.get('status') not in ('候选实现（目标版本待核验）', '未实现'):
            raise ValueError(f'WebSocket 实现记录状态无效: {key}')
        if record['status'] == '候选实现（目标版本待核验）':
            required = ('ym', 'implementation', 'positive_test', 'negative_test', 'environment', 'evidence')
            if any(not isinstance(record.get(field), str) or not record[field].strip() for field in required):
                raise ValueError(f'WebSocket 实现记录缺少有效证据字段: {key}')
        for field in ('status', 'ym', 'implementation', 'positive_test', 'negative_test', 'environment', 'evidence', 'verification'):
            if field in record:
                m['websocket']['items'][index][field] = record[field]
    n = m['seed_http_count']
    candidate_count = sum(
        1 for key, record in implementations.items()
        if key not in websocket_keys and record.get('status') == '候选实现（目标版本待核验）'
    )
    ws_candidate_count = sum(
        row['status'] == '候选实现（目标版本待核验）' for row in m['websocket']['items']
    )
    preface = ('> 自动生成；执行 `python3 -I scripts/emby_contract.py rebuild` 重建，'
               '`python3 -I scripts/emby_contract.py check` 检查。不要手改生成文件。\n\n')
    matrix = '# Emby 逐项兼容矩阵\n\n' + preface
    matrix += (f'静态种子不是目标全量清单；{n} 项中 {candidate_count} 项有本地候选实现记录，其余未实现。'
               '候选状态不表示目标版本通过。YM-003 仅负责清单工具，不充当路由实现编号。'
               '条件性接口均保留，不因授权或环境缺失删除。\n\n'
               '| method/path | operationId | 条件 | 实现 YM/位置 | 正向/异常测试 | 环境/证据 | 状态 |\n'
               '| --- | --- | --- | --- | --- | --- | --- |\n')
    for key, op in m['operations'].items():
        status = op.get('status', '未实现')
        ym = f'{op["ym"]} / {op["implementation"]}' if op.get('implementation') else '未分配 / 无'
        tests = f'{op["positive_test"]} / {op["negative_test"]}' if op.get('positive_test') else '无 / 无'
        evidence = f'{op["environment"]} / {op["evidence"]}' if op.get('evidence') else '未运行 / 无'
        matrix += f'| {cell(key)} | {cell(op["operationId"] or "文档缺项")} | 待目标实例核对 | {cell(ym)} | {cell(tests)} | {cell(evidence)} | {cell(status)} |\n'
    for title, section in [('WebSocket（非完整消息枚举）', 'websocket'), ('流媒体（非完整行为枚举）', 'streaming')]:
        matrix += f'\n## {title}\n\n| 标识 | 行为 | 方向 | 实现 YM/位置 | 正向/异常测试 | 环境/证据 | 状态 |\n| --- | --- | --- | --- | --- | --- | --- |\n'
        for row in m[section]['items']:
            if row['status'] == '候选实现（目标版本待核验）':
                implementation = f"{row['ym']} / {row['implementation']}"
                tests = f"{row['positive_test']} / {row['negative_test']}"
                evidence = f"{row['environment']} / {row['evidence']}"
            else:
                implementation, tests, evidence = '未分配 / 无', '无 / 无', '待目标实例核对 / 无'
            matrix += f"| {cell(row['key'])} | {cell(row['subject'])} | {cell(row['direction'])} | {cell(implementation)} | {cell(tests)} | {cell(evidence)} | {cell(row['status'])} |\n"
    diff = '# Emby 差异记录\n\n' + preface
    diff += (f'## 版本与证据边界\n\n- 种子声明版本：{cell(m["seed_version"])}；目标：{cell(m["target_version"])}。\n'
             '- 目标实例未提供，无法计算新增、删除、变更或真实行为差异；不是“零差异”。\n'
             '- 未解决差异数量未知；别名、格式、授权功能、插件边界、WS 消息与媒体行为均待核对。\n'
             '- 原始规格含第三方示例 servers URL，只存档，不访问、不作为测试目标。\n'
             '- HTTP 仅识别 OpenAPI 3.0 的八种标准方法；summary/description/parameters/$ref/x-* 等非操作字段保留或登记，绝不计作路由。\n'
             '- 引用原样保留且不联网解析；schema 引用不代表已生成或执行契约测试。\n\n'
             '## 静态文档缺项（不是已确认的目标服务端缺陷）\n\n| 操作 | 缺项或检查限制 |\n| --- | --- |\n')
    for key, op in m['operations'].items():
        if op['documentation_gaps']:
            diff += f'| {cell(key)} | {cell("；".join(op["documentation_gaps"]))} |\n'
    acceptance = '# Emby 可重建验收报告\n\n' + preface
    acceptance += (f'- 采集日期：{source["collected_on"]}；来源：{source["url"]}\n'
                   f'- 本地实现记录：静态种子 {n} 项中 {candidate_count} 项有本地候选实现记录；\n'
                   f'- 原始快照：[openapi-4.1.1.0.json]({source["snapshot"]})；SHA256：`{source["sha256"]}`\n'
                   f'- 种子：{cell(m["seed_version"])}，{m["seed_path_count"]} paths / {n} HTTP 操作。仅是静态清单数量。\n'
                   f'- 目标：{cell(m["target_version"])}；目标 HTTP、事件/命令、流媒体总数均未知，完整性未确认。\n'
                   f'- 本地候选实现记录：{candidate_count} 项；目标 Emby 目标版本实测通过 0，目标通过率不计算。\n'
                   f'- WS：4 组待核对需求，其中候选实现记录 {ws_candidate_count} 组、目标版本实测通过 0，完整消息总数未知；流媒体：6 组待核对需求，实测通过 0，完整行为总数未知。组数不等同目标操作数。\n'
                   '- 兼容性验收：未通过 / 受阻；缺少目标实例差分、全量剩余操作实现与至少两款独立第三方客户端真实互通。\n'
                   '- 未运行目标契约、真实播放、性能或客户端测试；没有模拟通过率，也没有本次回归结论。\n'
                   '- 本报告只反映静态输入。工具本身的真实测试、基准与执行环境见 [YM-003](../../features/YM-003.md)。\n\n'
                   '## 复验与后续门禁\n\n'
                   '1. 在仓库根目录执行 `python3 -I scripts/test_emby_contract.py`，再执行 `python3 -I scripts/emby_contract.py check`。离线检查不会修改快照。\n'
                   '2. 用 `git log -1 --format=%H -- scripts/emby_contract.py docs/api/emby/manifest.json` 取得工具/报告对应提交；报告不写自引用 SHA，避免重建漂移。\n'
                   '3. 按 [基线](baseline.md) 从授权目标实例实际 API Browser 导出契约，记录平台/构建/授权/配置；不要假定路径。另开功能更新导入输入与目标差异。\n'
                   '4. 给逐项实现分配 YM、实现位置、正向/异常测试和脱敏证据；在目标与 Yunova 等价数据上差分，验证写入副作用、WS 时序和媒体边界。\n'
                   '5. 至少两款独立第三方客户端与自研客户端交叉验证；仅在目标完整清单全部实测通过、未解决差异为零时宣称完整兼容。\n')
    return {'manifest.json': json.dumps(m, ensure_ascii=False, indent=2, sort_keys=True) + '\n',
            'matrix.md': matrix, 'differences.md': diff, 'acceptance.md': acceptance}


def build(root, check=False):
    source, _ = load_json(root / 'source.json')
    # 固定文件布局；不允许元数据诱导读取任意文件或访问网络。
    if source.get('snapshot') != 'snapshots/openapi-4.1.1.0.json':
        raise ValueError('不允许的 snapshot 路径')
    for key in ('url', 'collected_on', 'sha256', 'declared_version', 'target_version', 'bytes'):
        if key not in source:
            raise ValueError(f'来源元数据缺少 {key}')
    if source['url'] != 'https://swagger.emby.media/openapi.json':
        raise ValueError('来源不匹配')
    datetime.date.fromisoformat(source['collected_on'])
    if not isinstance(source['sha256'], str) or not re.fullmatch('[0-9a-f]{64}', source['sha256']):
        raise ValueError('无效 SHA256')
    spec, raw = load_json(root / source['snapshot'])
    if len(raw) != source['bytes'] or hashlib.sha256(raw).hexdigest() != source['sha256']:
        raise ValueError('快照大小或 SHA256 不匹配')
    if spec.get('info', {}).get('version') != source['declared_version']:
        raise ValueError('种子声明版本不匹配')
    implementations_path = root / 'implementations.json'
    implementations = load_json(implementations_path)[0] if implementations_path.is_file() else {}
    if not isinstance(implementations, dict):
        raise ValueError('实现记录必须是 method/path 对象')
    outputs = render(spec, source, implementations)
    stale = []
    for name, content in outputs.items():
        path = root / name
        if check:
            if not path.is_file() or path.read_bytes() != content.encode('utf-8'):
                stale.append(name)
        else:
            path.write_text(content, encoding='utf-8', newline='\n')
    if stale:
        raise ValueError('生成文件缺失或过期: ' + ', '.join(stale))
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=('rebuild', 'check'))
    args = parser.parse_args()
    try:
        build(ROOT, check=args.command == 'check')
    except (OSError, ValueError, TypeError, AttributeError, RecursionError) as exc:
        print(f'契约检查失败: {exc}', file=sys.stderr)
        return 1
    print('静态契约重建一致；不代表目标版本兼容' if args.command == 'check' else '已重建静态清单与报告')
    return 0


if __name__ == '__main__':
    sys.exit(main())
