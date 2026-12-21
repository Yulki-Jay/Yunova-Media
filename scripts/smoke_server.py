#!/usr/bin/env python3
"""在临时 PostgreSQL 18 中驱动真实服务，验证故障恢复和退出；不使用现有数据库。"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import secrets
import signal
import socket
import subprocess
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.request import build_opener, ProxyHandler

ROOT = Path(__file__).resolve().parents[1]
HTTP = build_opener(ProxyHandler({}))


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def run(*command: str, **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(command, check=True, capture_output=True, text=True, timeout=60, **kwargs)


def request(port: int, name: str) -> tuple[int, dict]:
    try:
        response = HTTP.open(f'http://127.0.0.1:{port}/api/v1/health/{name}', timeout=2)
    except HTTPError as error:
        response = error
    with response:
        assert response.headers['Cache-Control'] == 'no-store'
        return response.status, json.loads(response.read(4096))


def wait_status(process: subprocess.Popen, port: int, name: str, status: int) -> dict:
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise AssertionError('服务在健康检查前退出')
        try:
            code, body = request(port, name)
            if code == status:
                return body
        except (URLError, OSError):
            pass
        time.sleep(0.1)
    raise AssertionError(f'{name} 未在期限内返回 {status}')


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pg-bin', required=True, type=Path, help='PostgreSQL 18 bin 目录')
    parser.add_argument('--server', type=Path, default=ROOT / 'target/debug/yunova-server')
    args = parser.parse_args()
    pg = args.pg_bin.resolve()
    binary = str(args.server.resolve())
    assert run(str(pg / 'postgres'), '--version').stdout.startswith('postgres (PostgreSQL) 18.')
    secret = secrets.token_hex(24)
    with tempfile.TemporaryDirectory(prefix='yunova-smoke-') as directory:
        work = Path(directory)
        password = work / 'password'
        password.write_text(secret + '\n')
        password.chmod(0o600)
        data = work / 'pgdata'
        db_port, http_port = free_port(), free_port()
        while db_port == http_port:
            http_port = free_port()
        run(str(pg / 'initdb'), '-D', str(data), '-U', 'yunova_test',
            '--pwfile', str(password), '--auth=scram-sha-256', '--no-locale', '--encoding=UTF8')
        options = f'-h 127.0.0.1 -p {db_port} -c max_connections=10 -c shared_buffers=16MB'

        def pg_start() -> None:
            run(str(pg / 'pg_ctl'), '-D', str(data), '-l', str(work / 'postgres.log'), '-o', options, '-w', 'start')

        def pg_stop() -> None:
            run(str(pg / 'pg_ctl'), '-D', str(data), '-m', 'fast', '-w', 'stop')

        env = {**os.environ, 'YUNOVA_BIND': f'127.0.0.1:{http_port}',
               'DATABASE_URL': f'postgresql://yunova_test:{secret}@127.0.0.1:{db_port}/postgres?sslmode=disable',
               'YUNOVA_HEALTH_TIMEOUT_MS': '300', 'RUST_LOG': 'info,sqlx=off'}
        # 验证配置失败而不是 panic，日志不能包含连接串中的秘密。
        invalid = {**env, 'DATABASE_URL': f'mysql://user:{secret}@invalid/invalid'}
        result = subprocess.run([binary], env=invalid, text=True, capture_output=True, timeout=5)
        assert result.returncode != 0 and secret not in result.stdout + result.stderr
        missing = {k: v for k, v in env.items() if k != 'DATABASE_URL'}
        result = subprocess.run([binary], env=missing, text=True, capture_output=True, timeout=5)
        assert result.returncode != 0 and '缺少 DATABASE_URL' in result.stdout + result.stderr
        with (work / 'server.log').open('w+') as log:
            server = subprocess.Popen([binary], env=env, stdout=log, stderr=log)
            running = False
            try:
                assert wait_status(server, http_port, 'live', 200)['status'] == 'ok'
                assert wait_status(server, http_port, 'ready', 503)['status'] == 'not_ready'
                assert subprocess.run([binary, '--healthcheck'], env=env, timeout=5).returncode != 0
                print('PASS: 数据库尚未启动时 live=200、ready=503、容器探针失败')
                pg_start()
                running = True
                assert wait_status(server, http_port, 'ready', 200)['status'] == 'ready'
                run(binary, '--healthcheck', env=env)
                # 同一临时数据库用于 Rust 路由集成测试，绝不连接用户已有服务。
                cargo = os.environ.get('CARGO', 'cargo')
                result = run(cargo, 'test', '--workspace', '--locked', '--test', 'health', '--', '--ignored',
                             env={**env, 'TEST_DATABASE_URL': env['DATABASE_URL']}, cwd=ROOT)
                print(result.stdout.strip())
                print('PASS: PostgreSQL 18 真实 SQLx 连接/查询与探针成功')
                pg_stop()
                running = False
                before = time.monotonic()
                wait_status(server, http_port, 'ready', 503)
                assert time.monotonic() - before < 3
                assert request(http_port, 'live')[0] == 200
                pg_start()
                running = True
                wait_status(server, http_port, 'ready', 200)
                print('PASS: 数据库停止 ready=503、live=200；重启数据库同一服务恢复 ready=200')
                before = time.monotonic()
                server.send_signal(signal.SIGTERM)
                assert server.wait(timeout=15) == 0
                assert time.monotonic() - before < 13
                # 第二次启动验证 Ctrl-C 退出和未携带 DATABASE_URL 的独立探针。
                server = subprocess.Popen([binary], env=env, stdout=log, stderr=log)
                wait_status(server, http_port, 'ready', 200)
                run(binary, '--healthcheck', env=missing)
                server.send_signal(signal.SIGINT)
                assert server.wait(timeout=15) == 0
                print('PASS: SIGTERM、SIGINT 均非强制正常退出；配置/日志脱敏')
            finally:
                if server.poll() is None:
                    server.terminate()
                    try:
                        server.wait(timeout=15)
                    except subprocess.TimeoutExpired:
                        server.kill()
                        server.wait()
                if running:
                    pg_stop()
                log.seek(0)
                text = log.read()
                assert secret not in text and 'postgresql://' not in text
                for line in text.splitlines():
                    json.loads(line)
    print('服务进程级 smoke 全部通过，临时数据库/日志/凭据已清理')


if __name__ == '__main__':
    main()
