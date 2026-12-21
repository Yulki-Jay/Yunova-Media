#!/usr/bin/env python3
"""使用临时本地仓验证工程管理工具，不访问 GitHub。"""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import git_sync
import project_docs


def run(root, *args):
    return subprocess.check_output(['git', '-C', str(root), *args], text=True, stderr=subprocess.DEVNULL).strip()


class URLTests(unittest.TestCase):
    def test_allowlisted_transports(self):
        for value in ('https://github.com/Yulki-Jay/repo.git', 'git@github.com:Yulki-Jay/repo.git',
                      'ssh://git@github.com/Yulki-Jay/repo.git'):
            self.assertTrue(git_sync.allowed_url(value))

    def test_reject_other_owners_and_embedded_credentials(self):
        for value in ('https://github.com/other/repo.git', 'https://github.com.evil/Yulki-Jay/repo',
                      'https://token@github.com/Yulki-Jay/repo', 'file:///tmp/repo',
                      'ssh://git@github.com:2222/Yulki-Jay/repo'):
            self.assertFalse(git_sync.allowed_url(value))


class SyncTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.remote = self.root / 'remote.git'
        self.repo = self.root / 'repo'
        self.repo.mkdir()
        run(self.root, 'init', '--bare', str(self.remote))
        run(self.repo, 'init', '-b', 'dev')
        run(self.repo, 'config', 'user.name', 'Tool Test')
        run(self.repo, 'config', 'user.email', 'test@example.invalid')
        run(self.repo, 'remote', 'add', 'origin', str(self.remote))
        self.commit(self.repo, 'first')

    def commit(self, repo, content):
        (repo / 'entry').write_text(content)
        run(repo, 'add', 'entry')
        run(repo, 'commit', '-m', content)
        return run(repo, 'rev-parse', 'HEAD')

    def sync(self):
        # 仅测试注入本地仓策略；生产 CLI 不接受跳过 URL 策略的参数。
        return git_sync.sync_branch(self.repo, policy=lambda _: None)

    def clone(self):
        peer = self.root / 'peer'
        run(self.root, 'clone', '-b', 'dev', str(self.remote), str(peer))
        run(peer, 'config', 'user.name', 'Peer Test')
        run(peer, 'config', 'user.email', 'peer@example.invalid')
        return peer

    def test_first_and_repeated_push(self):
        for content in ('first', 'second'):
            if content == 'second':
                self.commit(self.repo, content)
            result = self.sync()
            self.assertEqual(result['sha'], result['remote_sha'])
            self.assertEqual(result['status'], '已推送并核验')

    def test_remote_ahead_is_verified_not_overwritten(self):
        self.sync()
        peer = self.clone()
        expected = self.commit(peer, 'peer update')
        run(peer, 'push', 'origin', 'dev')
        self.assertEqual(self.sync()['remote_sha'], expected)

    def test_divergence_fails_without_history_rewrite(self):
        self.sync()
        peer = self.clone()
        expected = self.commit(peer, 'peer update')
        run(peer, 'push', 'origin', 'dev')
        local = self.commit(self.repo, 'local update')
        with self.assertRaisesRegex(git_sync.SyncError, '分歧'):
            self.sync()
        self.assertEqual(run(self.repo, 'rev-parse', 'HEAD'), local)
        self.assertEqual(run(self.remote, 'rev-parse', 'dev'), expected)

    def test_rejected_push_preserves_commit_then_recovers(self):
        hook = self.remote / 'hooks/pre-receive'
        hook.write_text('#!/bin/sh\nexit 1\n')
        hook.chmod(0o700)
        local = run(self.repo, 'rev-parse', 'HEAD')
        with self.assertRaisesRegex(git_sync.SyncError, '推送失败'):
            self.sync()
        self.assertEqual(run(self.repo, 'rev-parse', 'HEAD'), local)
        hook.unlink()
        self.assertEqual(self.sync()['remote_sha'], local)

    def test_network_failure_then_recovery(self):
        run(self.repo, 'remote', 'set-url', 'origin', str(self.root / 'absent.git'))
        with self.assertRaisesRegex(git_sync.SyncError, '远端核验失败'):
            self.sync()
        run(self.repo, 'remote', 'set-url', 'origin', str(self.remote))
        self.assertEqual(self.sync()['status'], '已推送并核验')

    def test_production_rejects_local_remote(self):
        with self.assertRaisesRegex(git_sync.SyncError, 'URL'):
            git_sync.verify_remote(self.repo)

    def test_dirty_worktree_is_rejected(self):
        (self.repo / 'entry').write_text('not committed')
        with self.assertRaisesRegex(git_sync.SyncError, '未提交'):
            self.sync()


class DocsTests(unittest.TestCase):
    def test_current_links_and_features(self):
        self.assertEqual(project_docs.check_links(project_docs.ROOT), [])
        self.assertGreaterEqual(len(project_docs.features(project_docs.ROOT)), 1)

    def test_links_check_anchors_and_balanced_parentheses(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'docs').mkdir()
            (root / 'README.md').write_text(
                '# Home\n\n[heading](#home)\n[other](docs/target.md#target-heading)\n[file](docs/a(b).md)\n'
            )
            (root / 'CLAUDE.md').write_text('# Rules\n')
            (root / 'CHANGELOG.md').write_text('# Changes\n')
            (root / 'docs/target.md').write_text('# Target Heading\n')
            (root / 'docs/a(b).md').write_text('# Parentheses\n')
            self.assertEqual(project_docs.check_links(root), [])

    def test_duplicate_heading_slugs_and_fenced_headings(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'target.md'
            path.write_text('# Repeat\n# Repeat\n# Repeat-1\n# Repeat\n'
                            '```markdown\n# Not a heading\n```\n'
                            '~~~markdown\n# Also not a heading\n~~~\n')
            self.assertEqual(project_docs.anchors(path),
                             {'repeat', 'repeat-1', 'repeat-1-1', 'repeat-2'})

    def test_fenced_headings_do_not_satisfy_same_or_cross_file_links(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'docs').mkdir()
            (root / 'README.md').write_text(
                '# Home\n[bad](#example)\n[other](docs/example.md#example)\n'
                '```markdown\n# Example\n````\n'
            )
            (root / 'CLAUDE.md').write_text('# Rules\n')
            (root / 'CHANGELOG.md').write_text('# Changes\n')
            (root / 'docs/example.md').write_text('~~~markdown\n# Example\n')
            errors = project_docs.check_links(root)
            self.assertEqual(len(errors), 2)
            self.assertTrue(all('锚点' in error for error in errors))

    def test_links_check_missing_anchors(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'docs').mkdir()
            (root / 'README.md').write_text(
                '[missing](#not-there)\n[other](docs/target.md#also-missing)\n'
            )
            (root / 'CLAUDE.md').write_text('# Rules\n')
            (root / 'CHANGELOG.md').write_text('# Changes\n')
            (root / 'docs/target.md').write_text('# Target\n')
            errors = project_docs.check_links(root)
            self.assertEqual(len(errors), 2)
            self.assertTrue(all('锚点' in error for error in errors))

    def test_generated_index_commit_can_follow_feature_commit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            run(root.parent, 'init', str(root))
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            (root / 'docs/features').mkdir(parents=True)
            (root / 'docs/features/YM-001.md').write_text('# YM-001\n')
            (root / 'docs/features/YM-002.md').write_text('# YM-002\n')
            (root / 'docs/status.md').write_text('generated\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'feat(test): [YM-001] feature')
            base = run(root, 'rev-parse', 'HEAD')
            (root / 'docs/features/YM-002.md').write_text('# YM-002 revised\n')
            (root / 'docs/status.md').write_text('regenerated\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'docs(repo): [YM-001] refresh index and handoff')
            self.assertEqual(project_docs.check_commits(root, base), [])

    def test_feature_implementation_commit_can_follow_feature_record(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            run(root.parent, 'init', str(root))
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            (root / 'docs/features').mkdir(parents=True)
            (root / 'docs/features/YM-001.md').write_text('# YM-001 feature\n')
            (root / 'implementation.py').write_text('initial\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'feat(test): [YM-001] feature')
            base = run(root, 'rev-parse', 'HEAD')
            (root / 'implementation.py').write_text('follow-up\n')
            run(root, 'add', 'implementation.py')
            run(root, 'commit', '-m', 'feat(test): [YM-001] follow-up implementation')
            self.assertEqual(project_docs.check_commits(root, base), [])

    def test_generated_index_commit_cannot_hide_other_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            run(root.parent, 'init', str(root))
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            (root / 'docs/features').mkdir(parents=True)
            (root / 'docs/features/YM-001.md').write_text('# YM-001\n')
            (root / 'docs/status.md').write_text('generated\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'feat(test): [YM-001] feature')
            base = run(root, 'rev-parse', 'HEAD')
            (root / 'docs/status.md').write_text('regenerated\n')
            (root / 'scripts').mkdir()
            (root / 'scripts/unexpected.py').write_text('unexpected\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'docs(repo): [YM-001] mixed index')
            self.assertEqual(len(project_docs.check_commits(root, base)), 1)

    def test_docs_only_status_refresh_keeps_existing_feature(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            run(root.parent, 'init', str(root))
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            (root / 'docs/features').mkdir(parents=True)
            (root / 'docs/features/YM-001.md').write_text('# YM-001\n')
            (root / 'docs/status.md').write_text('old status\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'feat(test): [YM-001] feature')
            base = run(root, 'rev-parse', 'HEAD')
            (root / 'docs/status.md').write_text('new status\n')
            (root / 'docs/handoff.md').write_text('handoff\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'docs(repo): [YM-001] refresh status')
            self.assertEqual(project_docs.check_commits(root, base), [])

    def test_handoff_commit_rejects_added_feature_without_matching_id(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            run(root.parent, 'init', str(root))
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            (root / 'docs').mkdir()
            (root / 'docs/status.md').write_text('old status\n')
            (root / 'docs/handoff.md').write_text('old handoff\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'chore(init): seed')
            base = run(root, 'rev-parse', 'HEAD')
            (root / 'docs/features').mkdir()
            (root / 'docs/features/YM-002.md').write_text('# YM-002\n')
            (root / 'docs/status.md').write_text('new status\n')
            (root / 'docs/handoff.md').write_text('handoff [YM-001]\n')
            run(root, 'add', '.')
            run(root, 'commit', '-m', 'docs(repo): [YM-001] refresh handoff')
            self.assertEqual(len(project_docs.check_commits(root, base)), 1)

    def test_staged_code_accepts_untracked_feature_record_for_first_commit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'scripts').mkdir()
            (root / 'docs/features').mkdir(parents=True)
            (root / 'scripts/impl.py').write_text('implementation\n')
            (root / 'docs/features/YM-001.md').write_text('# YM-001\n')
            run(root, 'init')
            run(root, 'config', 'user.name', 'Docs Test')
            run(root, 'config', 'user.email', 'docs@example.invalid')
            run(root, 'add', 'scripts/impl.py')
            paths = run(root, 'diff', '--cached', '--name-only').splitlines()
            untracked = run(root, 'ls-files', '--others', '--exclude-standard').splitlines()
            self.assertEqual(paths, ['scripts/impl.py'])
            self.assertEqual(untracked, ['docs/features/YM-001.md'])
            self.assertTrue(any(path.startswith('docs/features/YM-') for path in untracked))

    def test_missing_feature_fields(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'docs/features').mkdir(parents=True)
            (root / 'docs/features/YM-001.md').write_text('# YM-001 测试\n')
            with self.assertRaisesRegex(ValueError, '状态'):
                project_docs.features(root)


if __name__ == '__main__':
    unittest.main(verbosity=2)
