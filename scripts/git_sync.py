#!/usr/bin/env python3
"""向已核验的 origin 同名开发分支推送并确认远端包含本地 SHA。"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]


class SyncError(RuntimeError):
    pass


def git(root: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(['git', '-C', str(root), *args], text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=check, timeout=90)


def allowed_url(value: str) -> bool:
    ssh = re.fullmatch(r'git@github\.com:([^/]+)/([^/]+?)(?:\.git)?', value, re.I)
    if ssh:
        return ssh[1].lower() == 'yulki-jay'
    parts = urlsplit(value)
    if parts.scheme not in ('https', 'ssh') or parts.hostname != 'github.com':
        return False
    if parts.password or parts.query or parts.fragment or parts.port:
        return False
    if parts.scheme == 'https' and parts.username:
        return False
    if parts.scheme == 'ssh' and parts.username != 'git':
        return False
    return re.fullmatch(r'/yulki-jay/[^/]+?(?:\.git)?', parts.path, re.I) is not None


def verify_remote(root: Path) -> None:
    urls = git(root, 'remote', 'get-url', '--all', 'origin').stdout.splitlines()
    urls += git(root, 'remote', 'get-url', '--push', '--all', 'origin').stdout.splitlines()
    if not urls or any(not allowed_url(url) for url in urls):
        raise SyncError('origin 存在非允许的实际 URL，未推送')
    # fetch 与所有 push 必须是同一项目；仅允许传输协议差异。
    names = {re.sub(r'\.git$', '', re.split(r'[:/]', u.rstrip('/'))[-1]).lower() for u in urls}
    if len(names) != 1:
        raise SyncError('origin fetch/push 不是同一项目，未推送')


def network(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    result = git(root, *args, check=False)
    network_error = re.search(r'could not resolve|failed to connect|timed out|unable to access.*connect', result.stderr, re.I)
    urls = git(root, 'remote', 'get-url', '--push', '--all', 'origin').stdout.splitlines()
    if result.returncode and network_error and all(u.startswith('https://github.com/') for u in urls):
        # 仅网络故障有限重试；认证、分歧及分支保护不通过代理重试。
        verify_remote(root)
        env = {**os.environ, 'https_proxy': 'http://127.0.0.1:7897',
               'http_proxy': 'http://127.0.0.1:7897', 'all_proxy': 'socks5://127.0.0.1:7897'}
        result = subprocess.run(['git', '-C', str(root), *args], text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, timeout=90)
    return result


def remote_sha(root: Path, ref: str) -> str | None:
    result = network(root, 'ls-remote', '--exit-code', '--refs', 'origin', ref)
    if result.returncode == 2:
        return None
    if result.returncode:
        raise SyncError('远端核验失败：' + result.stderr.strip())
    return result.stdout.split()[0]


def ancestor(root: Path, older: str, newer: str) -> bool:
    return git(root, 'merge-base', '--is-ancestor', older, newer, check=False).returncode == 0


def fetch_ref(root: Path, ref: str) -> str:
    result = network(root, 'fetch', '--no-tags', 'origin', ref)
    if result.returncode:
        raise SyncError('抓取远端失败：' + result.stderr.strip())
    return git(root, 'rev-parse', 'FETCH_HEAD').stdout.strip()


def sync_branch(root: Path, policy=verify_remote) -> dict[str, str]:
    policy(root)
    if git(root, 'status', '--porcelain').stdout.strip():
        raise SyncError('工作区未提交，先检查并完成当前功能提交')
    branch = git(root, 'symbolic-ref', '--quiet', '--short', 'HEAD').stdout.strip()
    if branch in ('main', 'master'):
        raise SyncError('不向默认分支自动推送，请使用开发分支')
    local = git(root, 'rev-parse', 'HEAD').stdout.strip()
    ref = f'refs/heads/{branch}'
    before = remote_sha(root, ref)
    if before and before != local:
        fetched = fetch_ref(root, ref)
        if ancestor(root, local, fetched):
            return {'branch': branch, 'sha': local, 'remote_sha': fetched, 'status': '已包含，远端已有更新'}
        if not ancestor(root, fetched, local):
            raise SyncError('本地与远端已分歧，保留双方历史并人工检查；未强推')
    policy(root)
    result = network(root, '-c', 'push.followTags=false', 'push', '--set-upstream',
                     'origin', f'HEAD:{ref}')
    if result.returncode:
        raise SyncError('推送失败，本地提交已保留：' + result.stderr.strip())
    after = remote_sha(root, ref)
    if after == local:
        return {'branch': branch, 'sha': local, 'remote_sha': after, 'status': '已推送并核验'}
    if after:
        fetched = fetch_ref(root, ref)
        if ancestor(root, local, fetched):
            return {'branch': branch, 'sha': local, 'remote_sha': fetched, 'status': '已推送，远端已有更新'}
    raise SyncError('推送后远端不包含本地提交，待核验；未重写历史')


def main() -> None:
    try:
        print(json.dumps(sync_branch(ROOT), ensure_ascii=False, indent=2))
    except (SyncError, subprocess.SubprocessError, ValueError) as error:
        raise SystemExit(str(error)) from error


if __name__ == '__main__':
    main()
