"""Protect the GitHub provenance chain used to promote timing evidence."""
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import accept


class GitHubCalibrationTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.destination = Path(self.directory.name)
        self.run = {'path': accept.WORKFLOW, 'event': 'workflow_dispatch', 'head_branch': 'main',
                    'head_repository': {'full_name': accept.REPO}, 'head_sha': 'a' * 40,
                    'run_attempt': 2, 'html_url': 'run-url'}
        self.job = {'name': 'measure (neoc)', 'conclusion': 'success', 'html_url': 'job-url'}
        self.artifact = {'id': 17, 'name': 'perf-neoc-1', 'expired': False}
        self.files = {
            'provenance.txt': self.run['head_sha'],
            'run.json': json.dumps({'mode': 'calibrate', 'run': '1', 'sha': self.run['head_sha']}),
            'neoc/gate.json': '{"passed": true}',
            'neoc/baseline.json': '{"configuration":{"suite":"neoc"},"rounds":3,"tests":{"example":{}}}',
        }
        for number in range(1, 4):
            self.files[f'neoc/round-{number:02d}/selection.json'] = '{"items":["example"]}'
            self.files[f'neoc/round-{number:02d}/receipts.jsonl'] = '{"nodeid":"example"}\n'

    def import_fixture(self, corrupt_digest=False):
        data = io.BytesIO()
        with zipfile.ZipFile(data, 'w') as archive:
            for name, content in self.files.items():
                archive.writestr(name, content)
        self.artifact['digest'] = 'sha256:' + hashlib.sha256(data.getvalue()).hexdigest()
        if corrupt_digest:
            self.artifact['digest'] = 'sha256:' + '0' * 64
        responses = {
            'actions/runs/1': self.run,
            'actions/runs/1/attempts/1/jobs?per_page=100': {'jobs': [self.job]},
            'actions/runs/1/artifacts?per_page=100': {'artifacts': [self.artifact]},
        }
        with patch.object(accept, 'api', side_effect=responses.__getitem__), \
                patch.object(accept.subprocess, 'check_output', return_value=data.getvalue()):
            accept.import_run(1, 'neoc', self.destination, attempt=1)

    def test_prior_attempt_records_digests_and_raw_samples(self):
        self.import_fixture()
        source = json.loads((self.destination / 'neoc.source.json').read_text())
        self.assertEqual(source['attempt'], 1)
        for field, file in [('snapshot_sha256', 'neoc.json'), ('raw_sha256', 'neoc.raw.json.gz')]:
            self.assertEqual(source[field], hashlib.sha256((self.destination / file).read_bytes()).hexdigest())

    def test_changed_archive_is_rejected(self):
        with self.assertRaisesRegex(ValueError, 'checksum'):
            self.import_fixture(corrupt_digest=True)

    def test_missing_round_is_rejected(self):
        del self.files['neoc/round-02/receipts.jsonl']
        with self.assertRaisesRegex(ValueError, 'receipts'):
            self.import_fixture()

    def test_check_run_is_rejected(self):
        self.files['run.json'] = self.files['run.json'].replace('calibrate', 'check')
        with self.assertRaisesRegex(ValueError, 'calibration'):
            self.import_fixture()

    def test_failed_measurement_is_rejected(self):
        self.job['conclusion'] = 'failure'
        with self.assertRaisesRegex(ValueError, 'successful job'):
            self.import_fixture()
