#!/usr/bin/env python3
"""检查功能记录、Markdown 本地链接和可重建索引，仅使用 Python 标准库。"""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import unicodedata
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


def markdown_link_targets(text: str):
    """Yield inline-link destinations while accepting balanced parentheses in paths."""
    marker = re.compile(r'\[[^\]\n]*\]\(')
    cursor = 0
    while match := marker.search(text, cursor):
        index = match.end()
        while index < len(text) and text[index].isspace():
            index += 1
        if index >= len(text):
            break
        if text[index] == '<':
            end = index + 1
            escaped = False
            while end < len(text):
                char = text[end]
                if escaped:
                    escaped = False
                elif char == '\\':
                    escaped = True
                elif char == '>':
                    break
                end += 1
            if end >= len(text):
                cursor = index + 1
                continue
            target = text[index + 1:end]
            cursor = end + 1
            yield target
            continue

        begin = index
        depth = 0
        escaped = False
        while index < len(text):
            char = text[index]
            if escaped:
                escaped = False
            elif char == '\\':
                escaped = True
            elif char == '(':
                depth += 1
            elif char == ')':
                if depth == 0:
                    break
                depth -= 1
            elif char.isspace() and depth == 0:
                break
            index += 1
        if index == len(text) or depth != 0:
            cursor = max(index, begin + 1)
            continue
        target = text[begin:index]
        # Skip an optional title and the rest of this link; the target is already known.
        close = index
        quoted = False
        escaped = False
        while close < len(text):
            char = text[close]
            if escaped:
                escaped = False
            elif char == '\\':
                escaped = True
            elif char in ('"', "'"):
                quoted = not quoted
            elif char == ')' and not quoted:
                break
            close += 1
        cursor = close + 1
        yield target


def github_heading_slug(title: str) -> str:
    """Approximate GitHub's heading slug while retaining Unicode letters."""
    title = re.sub(r'\s+#+\s*$', '', title.strip()).casefold()
    slug = []
    pending_dash = False
    for char in title:
        if char.isspace():
            pending_dash = bool(slug)
            continue
        category = unicodedata.category(char)
        if char in '-_' or category[0] in {'L', 'M', 'N'}:
            if pending_dash and slug and slug[-1] != '-':
                slug.append('-')
            slug.append(char)
            pending_dash = False
    return ''.join(slug).strip('-')


def without_fenced_code(text: str) -> str:
    """排除反引号/波浪号围栏，包括更长的关闭围栏和未关闭的示例。"""
    lines = []
    fence_char = None
    fence_size = 0
    for line in text.splitlines(keepends=True):
        marker = re.match(r'^[ \t]{0,3}(`{3,}|~{3,})(.*)$', line.rstrip('\r\n'))
        if fence_char is None:
            if marker:
                fence_char, fence_size = marker[1][0], len(marker[1])
            else:
                lines.append(line)
        elif marker and marker[1][0] == fence_char and len(marker[1]) >= fence_size and not marker[2].strip():
            fence_char = None
    return ''.join(lines)


def anchors(path: Path) -> set[str]:
    try:
        text = path.read_text(encoding='utf-8')
    except (OSError, UnicodeError):
        return set()
    text = without_fenced_code(text)
    found = set(re.findall(r'\b(?:id|name)\s*=\s*["\']([^"\']+)', text, re.I))
    generated_slugs: set[str] = set()
    for line in text.splitlines():
        heading = re.match(r'^\s{0,3}#{1,6}\s+(.+?)\s*$', line)
        if heading:
            explicit = re.search(r'\s*\{#([^}]+)\}\s*$', heading[1])
            title = heading[1][:explicit.start()] if explicit else heading[1]
            base = github_heading_slug(title)
            slug = base
            suffix = 0
            while slug in generated_slugs:
                suffix += 1
                slug = f'{base}-{suffix}'
            generated_slugs.add(slug)
            found.add(slug)
            if explicit:
                found.add(explicit[1])
    return found


def check_links(root: Path) -> list[str]:
    errors = []
    paths = [root / 'README.md', root / 'CLAUDE.md', root / 'CHANGELOG.md', *sorted((root / 'docs').rglob('*.md'))]
    for path in paths:
        if not path.is_file():
            errors.append(f'{path.relative_to(root)}: 文件不存在')
            continue
        # 代码块里的示例不是文档链接；内联代码同样排除。
        text = without_fenced_code(path.read_text())
        text = re.sub(r'`[^`\n]+`', '', text)
        for target in markdown_link_targets(text):
            try:
                parsed = urlsplit(target.strip('<>'))
            except ValueError:
                errors.append(f'{path.relative_to(root)}: 无效本地链接 {target}')
                continue
            if parsed.scheme or parsed.netloc:
                continue
            resolved = (path.parent / unquote(parsed.path)).resolve() if parsed.path else path.resolve()
            if not resolved.is_relative_to(root.resolve()) or not resolved.exists():
                errors.append(f'{path.relative_to(root)}: 无效本地链接 {target}')
                continue
            if parsed.fragment and unquote(parsed.fragment) not in anchors(resolved):
                errors.append(f'{path.relative_to(root)}: 无效本地锚点 {target}')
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
            feature_path = f'docs/features/{identifier}.md'
            if feature_path in paths:
                continue
            docs_only = bool(paths) and all(
                path in {'CHANGELOG.md', 'README.md'} or path.startswith('docs/')
                for path in paths
            )
            new_feature_paths = [path for path in paths
                                 if re.fullmatch(r'docs/features/YM-\d{3,}\.md', path)]
            new_feature_ids = set()
            for added_path in new_feature_paths:
                result = subprocess.run(
                    ['git', '-C', str(root), 'diff-tree', '--root', '--no-commit-id',
                     '--diff-filter=A', '--name-only', '-r', sha, '--', added_path],
                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, check=False)
                if result.returncode == 0 and added_path in result.stdout.splitlines():
                    new_feature_ids.add(added_path)
            # 后续文档/交接修订可引用 parent tree 已有的功能记录；混入代码仍须同次提交功能记录。
            prior_path = subprocess.run(
                ['git', '-C', str(root), 'cat-file', '-e', f'{sha}^:{feature_path}'],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
            # 文档-only 提交可以更新既有记录/交接；不得同时添加任何新功能记录，
            # 即便它与生成索引/另一功能编号不同。
            if docs_only and prior_path.returncode == 0 and not new_feature_ids:
                continue
            # A later implementation commit may continue an already-recorded YM
            # feature. Keep the guard strict for docs commits and unrelated
            # mixed commits: only a conventional implementation subject carrying
            # the same YM identifier gets this continuation exception.
            subject = git(root, 'show', '-s', '--format=%s', sha)
            implementation_subject = subject.startswith(("feat:", "feat(", "fix:", "fix(", "refactor:", "refactor(", "test:", "test(", "chore:", "chore("))
            if prior_path.returncode == 0 and implementation_subject and f'[{identifier}]' in subject:
                continue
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
        # Stage 0: new/untracked feature files may intentionally accompany implementation.
        # The exact commit-level relationship is enforced by --base once committed.
        staged = git(ROOT, 'diff', '--cached', '--name-only', '--diff-filter=ACMR').splitlines()
        has_feature = any(item.startswith('docs/features/YM-') and item.endswith('.md') for item in staged)
        if not has_feature:
            untracked = git(ROOT, 'ls-files', '--others', '--exclude-standard').splitlines()
            has_feature = any(item.startswith('docs/features/YM-') and item.endswith('.md') for item in untracked)
        # If the staged set contains implementation but no feature file yet,
        # consult the tracked working tree as documentation; --base later verifies
        # that the committed functional change carries the corresponding feature ID.
        if not has_feature:
            has_feature = any(path.stem.startswith('YM-') for path in (ROOT / 'docs/features').glob('YM-*.md'))
        if staged and not has_feature:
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
