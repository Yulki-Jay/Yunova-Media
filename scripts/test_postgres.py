#!/usr/bin/env python3
"""在独立临时 PostgreSQL 18 中运行当前迁移与所有数据库测试，不使用已有数据库。"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import secrets
import shlex
import socket
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def execute(command: list[str], *, env: dict[str, str] | None = None,
            timeout: int = 600, quiet: bool = False) -> str:
    result = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True,
                            timeout=timeout, check=False)
    if not quiet or result.returncode:
        # URL/密码只放环境，不放 argv；失败输出也清除测试密码。
        output = result.stdout + result.stderr
        for key in ('DATABASE_URL', 'TEST_DATABASE_URL', 'PGPASSWORD'):
            value = (env or {}).get(key)
            if value:
                output = output.replace(value, '[REDACTED]')
        print(output, end='', flush=True)
    if result.returncode:
        raise RuntimeError(f'{Path(command[0]).name} 失败，退出码 {result.returncode}')
    return result.stdout


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pg-bin', type=Path, required=True)
    args = parser.parse_args()
    pg = args.pg_bin.resolve()
    version = execute([str(pg / 'postgres'), '--version'], quiet=True).strip()
    if not version.startswith('postgres (PostgreSQL) 18.'):
        raise SystemExit('需要 PostgreSQL 18')
    print(f'数据库测试运行时：{version}', flush=True)
    cargo = os.environ.get('CARGO', 'cargo')
    execute([cargo, 'build', '--workspace', '--locked', '--bin', 'yunova-server'])
    metadata = execute([cargo, 'metadata', '--format-version', '1', '--no-deps', '--locked'], quiet=True)
    import json
    target = Path(json.loads(metadata)['target_directory'])
    binary = str(target / 'debug/yunova-server')
    with tempfile.TemporaryDirectory(prefix='yunova-database-tests-') as directory:
        work = Path(directory)
        secret = secrets.token_hex(24)
        password = work / 'password'
        password.write_text(secret + '\n')
        password.chmod(0o600)
        data = work / 'data'
        execute([str(pg / 'initdb'), '-D', str(data), '-U', 'yunova_test',
                 '--pwfile', str(password), '--auth=scram-sha-256', '--no-locale',
                 '--encoding=UTF8'], quiet=True)
        port = free_port()
        options = shlex.join(['-h', '127.0.0.1', '-p', str(port),
                              '-c', 'unix_socket_directories=', '-c', 'max_connections=30',
                              '-c', 'shared_buffers=16MB'])
        env = {**os.environ,
               'DATABASE_URL': f'postgresql://yunova_test:{secret}@127.0.0.1:{port}/postgres?sslmode=disable',
               'PGPASSWORD': secret, 'RUST_LOG': 'info,sqlx=off'}
        env['TEST_DATABASE_URL'] = env['DATABASE_URL']
        try:
            execute([str(pg / 'pg_ctl'), '-D', str(data), '-l', str(work / 'postgres.log'),
                     '-o', options, '-w', 'start'], env=env, quiet=True)
            execute([binary, '--migrate'], env=env)
            execute([binary, '--migrate'], env=env)
            result = execute([str(pg / 'psql'), '-h', '127.0.0.1', '-p', str(port),
                              '-U', 'yunova_test', '-d', 'postgres', '-At',
                              '-c', 'SELECT count(*) FROM _sqlx_migrations WHERE success'],
                             env=env, quiet=True)
            if int(result.strip()) < 1:
                raise RuntimeError('没有成功的 SQLx 迁移记录')
            print('PASS：当前二进制迁移幂等，SQLx 版本表存在', flush=True)
            execute([cargo, 'test', '--workspace', '--locked', '--', '--ignored', '--test-threads=1'],
                    env=env)
        finally:
            # 仅控制本次创建的集群；不以模式杀进程，不删除用户数据。
            stopped = subprocess.run([str(pg / 'pg_ctl'), '-D', str(data), '-m', 'immediate', '-w', 'stop'],
                                     cwd=ROOT, capture_output=True, text=True, timeout=30)
            if stopped.returncode and (data / 'postmaster.pid').exists():
                raise RuntimeError('临时 PostgreSQL 未能结束，需检查该测试实例')
    print('PASS：全部数据库测试通过，专用集群与临时凭据已清理', flush=True)


if __name__ == '__main__':
    main()
