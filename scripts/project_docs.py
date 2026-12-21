#!/usr/bin/env python3
"""检查功能记录、Markdown 本地链接和可重建索引，仅使用 Python 标准库。"""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import subprocess
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
STATES = {'待开发', '开发中', '进行中', '待验证', '已通过', '已集成', '受阻'}


def git(root: Path, *args: str) -> str:
    return subprocess.check_output(['git', '-C', str(root), *args], text=True).strip()


def features(root: Path) -> list[dict[str, str]]:
    rows = []
    for path in sorted((root / 'docs/features').glob('YM-*.md')):
        text = path.read_text()
        match = re.search(r'^# (YM-\d{3,}) (.+)$', text, re.M)
        if not match or path.stem != match[1]:
            raise ValueError(f'{path.relative_to(root)}: 标题与编号不匹配')
        row = {'id': match[1], 'title': match[2]}
        for field in ('状态', '负责人', '日期', '依赖'):
            value = re.search(rf'^- {field}：(.+)$', text, re.M)
            if not value:
                raise ValueError(f'{path.relative_to(root)}: 缺少 {field}')
            row[field] = value[1]
        if row['状态'] not in STATES:
            raise ValueError(f"{row['id']}: 未知状态 {row['状态']}")
        rows.append(row)
    return rows


def generated(root: Path) -> dict[str, str]:
    rows = features(root)
    status = ['# 功能状态（自动生成）', '',
              '由 `python3 -I scripts/project_docs.py --write` 从功能记录生成；计划中尚未开工的编号见 [路线图](roadmap.md)。', '',
              '功能记录通过不等于对应里程碑或所有平台通过；真实验证范围与限制以各功能记录为准。', '',
              '| 编号 | 功能 | 状态 | 负责人 | 日期 |', '| --- | --- | --- | --- | --- |']
    changes = ['# 变更记录（自动生成）', '', '由功能记录生成；提交 SHA 通过 `git log --oneline --grep=\\[YM-` 查询，避免为记录自身哈希反复提交。', '']
    for row in rows:
        status.append(f"| [{row['id']}](features/{row['id']}.md) | {row['title']} | {row['状态']} | {row['负责人']} | {row['日期']} |")
        changes.append(f"- {row['日期']} · [{row['id']}](docs/features/{row['id']}.md) · {row['title']}（{row['状态']}）")
    return {'docs/status.md': '\n'.join(status) + '\n', 'CHANGELOG.md': '\n'.join(changes) + '\n'}


def check_links(root: Path) -> list[str]:
    errors = []
    paths = [root / 'README.md', root / 'CLAUDE.md', root / 'CHANGELOG.md', *sorted((root / 'docs').rglob('*.md'))]
    for path in paths:
        if not path.is_file():
            errors.append(f'{path.relative_to(root)}: 文件不存在')
            continue
        # 代码块里的示例不是文档链接；内联代码同样排除。
        text = re.sub(r'```.*?```', '', path.read_text(), flags=re.S)
        text = re.sub(r'`[^`\n]+`', '', text)
        for target in re.findall(r'\[[^\]\n]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)', text):
            parsed = urlsplit(target.strip('<>'))
            if parsed.scheme or parsed.netloc or not parsed.path:
                continue
            resolved = (path.parent / unquote(parsed.path)).resolve()
            if not resolved.is_relative_to(root.resolve()) or not resolved.exists():
                errors.append(f'{path.relative_to(root)}: 无效本地链接 {target}')
    return errors


def check_commits(root: Path, base: str) -> list[str]:
    errors = []
    for sha in git(root, 'rev-list', '--reverse', f'{base}..HEAD').splitlines():
        subject = git(root, 'show', '-s', '--format=%s', sha)
        ids = re.findall(r'\[(YM-\d{3,})\]', subject)
        if not ids:
            errors.append(f'{sha[:8]}: 提交摘要缺少 YM 编号')
            continue
        paths = git(root, 'diff-tree', '--root', '--no-commit-id', '--name-only', '-r', sha).splitlines()
        for identifier in ids:
            if f'docs/features/{identifier}.md' not in paths:
                errors.append(f'{sha[:8]}: 缺少同次提交的 {identifier} 功能记录')
    return errors


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--write', action='store_true')
    group.add_argument('--check', action='store_true')
    group.add_argument('--staged', action='store_true')
    parser.add_argument('--base', help='额外检查此基准后的每个提交包含同号功能记录')
    args = parser.parse_args()
    if args.staged:
        paths = git(ROOT, 'diff', '--cached', '--name-only', '--diff-filter=ACMR').splitlines()
        if paths and not any(re.fullmatch(r'docs/features/YM-\d{3,}\.md', p) for p in paths):
            raise SystemExit('暂存变更缺少功能记录')
        print('暂存功能记录检查通过')
        return
    errors = []
    for name, content in generated(ROOT).items():
        path = ROOT / name
        if args.write:
            path.write_text(content)
        elif not path.exists() or path.read_text() != content:
            errors.append(f'{name}: 索引过期，请运行 --write')
    errors.extend(check_links(ROOT))
    if args.base:
        errors.extend(check_commits(ROOT, args.base))
    if errors:
        raise SystemExit('\n'.join(errors))
    print('功能记录、索引及本地链接检查通过')


if __name__ == '__main__':
    main()
