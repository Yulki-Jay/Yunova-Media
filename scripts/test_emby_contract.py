#!/usr/bin/env python3
"""标准库离线测试；用显式绝对路径加载受信任的仓库脚本，兼容 python -I。"""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

SCRIPT = Path(__file__).resolve().with_name('emby_contract.py')
MODULE = importlib.util.spec_from_file_location('emby_contract', SCRIPT)
contract = importlib.util.module_from_spec(MODULE)
MODULE.loader.exec_module(contract)


def fixture():
    return {'openapi': '3.0.1', 'info': {'version': '4.1.1.0'}, 'paths': {
        '/Items/{Id}': {
            'summary': '路径描述', 'description': '不是操作',
            'parameters': [{'name': 'Id', 'in': 'path', 'schema': {'type': 'string'}}],
            'x-extra': {'anything': 'kept'},
            'get': {'operationId': 'getItem', 'summary': '详情',
                    'parameters': [{'name': 'Fields', 'in': 'query', 'schema': {'type': 'string'}}],
                    'responses': {'200': {'content': {'application/json': {
                        'schema': {'$ref': '#/components/schemas/Item'}}}}}},
            'post': {'operationId': 'updateItem', 'requestBody': {'content': {
                'application/xml': {'schema': {'$ref': '#/components/schemas/Item'}}}},
                'responses': {'204': {'description': 'success'}}}}},
        'components': {'schemas': {'Item': {'type': 'object'}}}}


def source(raw):
    return {'url': 'https://swagger.emby.media/openapi.json', 'collected_on': '2026-12-21',
            'snapshot': 'snapshots/openapi-4.1.1.0.json', 'sha256': hashlib.sha256(raw).hexdigest(),
            'bytes': len(raw), 'declared_version': '4.1.1.0', 'target_version': '4.10.3.0'}


class ContractTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / 'snapshots').mkdir()
        self.raw = json.dumps(fixture()).encode()
        (self.root / 'snapshots/openapi-4.1.1.0.json').write_bytes(self.raw)
        (self.root / 'source.json').write_text(json.dumps(source(self.raw)))

    def test_method_path_and_non_http_fields(self):
        m = contract.inventory(fixture(), source(self.raw))
        self.assertEqual(set(m['operations']), {'GET /Items/{Id}', 'POST /Items/{Id}'})
        self.assertEqual(m['seed_http_count'], 2)
        self.assertEqual(len(m['ignored_path_fields']), 4)
        self.assertFalse(m['target_complete'])
        self.assertIsNone(m['target_total'])
        self.assertTrue(all(o['status'] == '未实现' for o in m['operations'].values()))

    def test_preserves_formats_parameters_components_refs(self):
        spec = fixture()
        m = contract.inventory(spec, source(self.raw))
        op = m['operations']['GET /Items/{Id}']
        self.assertEqual(op['formats'], ['application/json'])
        self.assertEqual(op['operationId'], 'getItem')
        self.assertEqual(op['source_operation'], spec['paths']['/Items/{Id}']['get'])
        self.assertEqual(op['source_path_item']['parameters'], spec['paths']['/Items/{Id}']['parameters'])
        self.assertEqual(op['schema_refs'], ['#/components/schemas/Item'])
        self.assertEqual(m['components'], spec['components'])
        self.assertEqual(m['operations']['POST /Items/{Id}']['formats'], ['application/xml'])

    def test_duplicate_json_keys_rejected(self):
        for raw in (b'{"paths":{"/x":{},"/x":{}}}', b'{"paths":{"/x":{"get":{},"get":{}}}}',
                    b'{"x":1,"x":2}'):
            with self.subTest(raw=raw):
                path = self.root / 'bad.json'
                path.write_bytes(raw)
                with self.assertRaisesRegex(ValueError, '重复'):
                    contract.load_json(path)

    def test_rejects_uppercase_method_collision(self):
        spec = fixture()
        spec['paths']['/Items/{Id}']['GET'] = {}
        with self.assertRaisesRegex(ValueError, '必须小写'):
            contract.inventory(spec, source(self.raw))

    def test_all_http_methods(self):
        spec = fixture()
        spec['paths'] = {'/x': {method: {} for method in contract.METHODS}}
        self.assertEqual(contract.inventory(spec, source(self.raw))['seed_http_count'], 8)

    def test_documentation_gaps_not_silent_success(self):
        spec = fixture()
        spec['paths'] = {'/x': {'get': {}}}
        m = contract.inventory(spec, source(self.raw))
        op = m['operations']['GET /x']
        self.assertIsNone(op['operationId'])
        self.assertIn('缺少 responses', op['documentation_gaps'])
        self.assertIn('缺少 operationId', op['documentation_gaps'])
        self.assertTrue(any('媒体类型' in text for text in op['documentation_gaps']))
        self.assertEqual(op['status'], '未实现')

    def test_external_refs_preserved_not_fetched(self):
        spec = fixture()
        spec['paths']['/Items/{Id}']['get']['responses'] = {'200': {'$ref': 'https://example.invalid/responses'}}
        m = contract.inventory(spec, source(self.raw))
        self.assertIn('https://example.invalid/responses', m['operations']['GET /Items/{Id}']['schema_refs'])
        self.assertTrue(m['operations']['GET /Items/{Id}']['documentation_gaps'])

    def test_bad_structure_rejected(self):
        for value in ([], None, {'openapi': '2.0'}, {'openapi': '3.0.1', 'info': {}},
                      {'openapi': '3.0.1', 'info': {'version': 'v'}, 'paths': {}}):
            with self.subTest(value=value), self.assertRaises((ValueError, AttributeError)):
                contract.inventory(value, source(self.raw))
        for field, value in [('get', []), ('parameters', {}), ('get', {'responses': []}),
                             ('get', {'parameters': [None]}), ('get', {'requestBody': []}),
                             ('get', {'responses': {'200': {'content': []}}})]:
            spec = fixture()
            spec['paths']['/Items/{Id}'][field] = value
            with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                contract.inventory(spec, source(self.raw))

    def test_invalid_json_and_nonfinite_numbers(self):
        for raw in (b'{bad}', b'[]', b'null', b'\xff', b'{"x":NaN}', b'{"x":Infinity}',
                    b'{"x":-Infinity}', b'{"x":1e999}'):
            path = self.root / 'bad.json'
            path.write_bytes(raw)
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                contract.load_json(path)

    def test_size_limit(self):
        with mock.patch.object(contract, 'MAX_BYTES', 10):
            with self.assertRaisesRegex(ValueError, '限制'):
                contract.load_json(self.root / 'source.json')

    def test_deep_json_fails_cleanly(self):
        path = self.root / 'deep.json'
        path.write_text('{"x":' + '[' * 2000 + '0' + ']' * 2000 + '}')
        with self.assertRaises(ValueError):
            contract.load_json(path)

    def test_candidate_implementation_records_render_without_claiming_target_pass(self):
        key = 'GET /Items/{Id}'
        record = {
            'status': '候选实现（目标版本待核验）', 'ym': 'YM-008',
            'implementation': 'src/playback/info.rs', 'positive_test': 'test-positive',
            'negative_test': 'test-negative', 'environment': 'PostgreSQL 18.7',
            'evidence': 'local integration evidence'
        }
        outputs = contract.render(fixture(), source(self.raw), {key: record})
        self.assertIn('1 项有本地候选实现记录', outputs['matrix.md'])
        self.assertIn('候选实现（目标版本待核验）', outputs['matrix.md'])
        self.assertIn('目标 Emby 目标版本实测通过 0', outputs['acceptance.md'])
        manifest = json.loads(outputs['manifest.json'])
        self.assertEqual(manifest['operations'][key]['ym'], 'YM-008')
        with self.assertRaisesRegex(ValueError, '未知 HTTP 操作'):
            contract.render(fixture(), source(self.raw), {'GET /missing': record})
        with self.assertRaisesRegex(ValueError, '证据字段'):
            contract.render(fixture(), source(self.raw), {key: {**record, 'evidence': ''}})

    def test_rebuild_deterministic_and_check_read_only(self):
        first = contract.build(self.root)
        before = {name: (self.root / name).read_bytes() for name in contract.GENERATED}
        self.assertEqual(first, contract.build(self.root))
        contract.build(self.root, check=True)
        self.assertEqual(before, {name: (self.root / name).read_bytes() for name in contract.GENERATED})
        # 输入字典顺序不应改变输出。
        spec = fixture()
        reordered = copy.deepcopy(spec)
        reordered['paths']['/Items/{Id}'] = dict(reversed(list(spec['paths']['/Items/{Id}'].items())))
        self.assertEqual(contract.render(spec, source(self.raw)), contract.render(reordered, source(self.raw)))

    def test_check_detects_each_missing_or_stale_output(self):
        for name in contract.GENERATED:
            contract.build(self.root)
            path = self.root / name
            path.unlink()
            with self.subTest(name=name, case='missing'), self.assertRaisesRegex(ValueError, name):
                contract.build(self.root, check=True)
            self.assertFalse(path.exists())
            path.write_text('tampered')
            with self.subTest(name=name, case='stale'), self.assertRaisesRegex(ValueError, name):
                contract.build(self.root, check=True)
            self.assertEqual(path.read_text(), 'tampered')

    def test_sha_size_and_version_integrity(self):
        for key, value in [('sha256', '0' * 64), ('bytes', 0), ('declared_version', '4.10.3.0'),
                           ('collected_on', 'not a date'), ('snapshot', '../../private.json'),
                           ('url', 'https://example.invalid')]:
            metadata = source(self.raw)
            metadata[key] = value
            (self.root / 'source.json').write_text(json.dumps(metadata))
            with self.subTest(key=key), self.assertRaises(ValueError):
                contract.build(self.root)
            self.assertFalse((self.root / 'manifest.json').exists())

    def test_separate_unknown_boundaries_and_no_percentage(self):
        outputs = contract.render(fixture(), source(self.raw))
        m = json.loads(outputs['manifest.json'])
        for section in ('websocket', 'streaming'):
            self.assertFalse(m[section]['complete'])
            self.assertTrue(all(row['evidence'] is None for row in m[section]['items']))
        self.assertIn('目标通过率不计算', outputs['acceptance.md'])
        self.assertIn('不是“零差异”', outputs['differences.md'])
        self.assertNotIn('100%', outputs['acceptance.md'])

    def test_upstream_markdown_is_escaped(self):
        spec = fixture()
        spec['paths']['/Items/{Id}']['get']['operationId'] = '<script>|x\n`bad`'
        outputs = contract.render(spec, source(self.raw))
        self.assertNotIn('<script>', outputs['matrix.md'])
        self.assertIn('&lt;script&gt;&#124;x &#96;bad&#96;', outputs['matrix.md'])

    def test_repository_snapshot_and_cli(self):
        spec, raw = contract.load_json(contract.ROOT / 'snapshots/openapi-4.1.1.0.json')
        metadata, _ = contract.load_json(contract.ROOT / 'source.json')
        self.assertEqual(hashlib.sha256(raw).hexdigest(), metadata['sha256'])
        m = contract.inventory(spec, metadata)
        self.assertEqual(m['seed_http_count'], 447)
        self.assertEqual(m['seed_path_count'], 356)
        self.assertEqual(len(m['components']['schemas']), 201)
        result = subprocess.run([sys.executable, '-I', str(SCRIPT), 'check'], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main(verbosity=2)
