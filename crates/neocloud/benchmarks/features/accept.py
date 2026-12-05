"""Import a successful main-branch calibration and keep its GitHub provenance."""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import zipfile

HERE = Path(__file__).resolve().parent
REPO = 'flying-dice/neoc'
SUITES = ('modules', 'cli', 'platform', 'neoc', 'neoc-host', 'neocloud-api', 'neocloud-ui', 'neocloud-embedded', 'neocloud-offline', 'embedding')
WORKFLOW = '.github/workflows/performance-matrix.yml'


def api(path):
    return json.loads(subprocess.check_output(['gh','api', f'repos/{REPO}/{path}']))


def verify_control_inputs(revision, files):
    root = HERE.parents[3]
    changed = subprocess.check_output(
        ['git', 'diff', '--name-only', revision, '--', *files], cwd=root, text=True,
    ).splitlines()
    if changed:
        raise ValueError('calibration differs from the current fixtures: ' + ', '.join(changed))


def import_run(run_id, suite, output, attempt=None):
    run = api(f'actions/runs/{run_id}')
    if (run['path'] != WORKFLOW or run['event'] != 'workflow_dispatch' or
            run['head_branch'] != 'main' or run['head_repository']['full_name'] != REPO):
        raise ValueError('expected a manual main-branch run of the performance matrix')
    if attempt is None:
        attempt = run['run_attempt']
    if not 1 <= attempt <= run['run_attempt']:
        raise ValueError('attempt is outside the recorded GitHub run history')
    lane = 'modules' if suite == 'cli' else suite
    jobs = api(f'actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100')['jobs']
    job = next((j for j in jobs if j['name'] == f'measure ({lane})'), None)
    if not job or job['conclusion'] != 'success':
        raise ValueError(f'missing successful job for {lane}, attempt {attempt}')
    artifacts = api(f'actions/runs/{run_id}/artifacts?per_page=100')['artifacts']
    artifact = next((a for a in artifacts if a['name'] == f'perf-{lane}-{attempt}'), None)
    if not artifact or artifact['expired']:
        raise ValueError('missing or expired measurement artifact')
    data = subprocess.check_output(['gh','api',f'repos/{REPO}/actions/artifacts/{artifact["id"]}/zip'])
    digest = 'sha256:' + hashlib.sha256(data).hexdigest()
    if digest != artifact['digest']:
        raise ValueError('artifact checksum mismatch')
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        def read(name):
            return json.loads(archive.read(name))
        provenance = archive.read('provenance.txt').decode()
        if run['head_sha'] not in provenance.splitlines():
            raise ValueError('artifact source mismatch')
        if 'run.json' in archive.namelist():
            receipt = read('run.json')
            if (receipt['mode'], receipt['run'], receipt['sha']) != ('calibrate', str(run_id), run['head_sha']):
                raise ValueError('not a matching calibration')
        else:
            # Earlier workflows recorded their MODE in the Actions step environment.
            log = subprocess.check_output(['gh','api',f'repos/{REPO}/actions/jobs/{job["id"]}/logs'], text=True)
            if not re.search(r'^.*?\sMODE: calibrate\s*$', log, re.M):
                raise ValueError('missing calibration receipt')
        name = 'modules.json' if suite == 'modules' else f'{suite}/baseline.json'
        encoded = archive.read(name)
        reference = json.loads(encoded)
        raw = {}
        if suite == 'modules':
            import sys
            sys.path.insert(0, str(HERE.parents[2] / 'neoc/benchmarks/openresty'))
            from paired import bad_report, build_inputs, cases, fixture_id
            if reference['control'].get('inputs') != build_inputs():
                raise ValueError('module calibration uses different dependency or service inputs')
            rows = cases()['cases']
            for section, timed in (('cases', True), ('neoc_only', False)):
                expected = {row['id']: fixture_id(row) for row in rows if row['comparator']['timed'] == timed}
                observed = {key: item['fixture'] for key, item in reference.get(section, {}).items()}
                if expected != observed:
                    raise ValueError(f'module calibration has stale or missing {section} fixtures')
            if reference['source'] != run['head_sha'] or bad_report(reference) or reference['rounds'] < 7:
                raise ValueError('incomplete or invalid paired module report')
        elif suite == 'platform':
            verify_control_inputs(run['head_sha'], [
                'crates/neocloud/benchmarks/features/platform',
                'crates/neoc/benchmarks/openresty/Dockerfile.openresty',
                'crates/neoc/benchmarks/openresty/openresty-rocks.txt',
            ])
            if (not read('platform/gate.json')['passed'] or reference['rounds'] < 3 or
                    reference['source'] != run['head_sha'] or
                    set(reference['cases']) != {'env', 'node', 'kv', 'queue', 'cron'}):
                raise ValueError('platform calibration failed')
            for item in archive.namelist():
                if item.startswith('platform/') and item.endswith('.jsonl'):
                    raw[item] = archive.read(item).decode()
            if not raw:
                raise ValueError('missing paired platform trials')
        elif suite != 'cli':
            gate = read(f'{suite}/gate.json')
            if (not gate['passed'] or reference['configuration']['suite'] != suite or
                    reference['rounds'] < 3 or not reference['tests']):
                raise ValueError('incomplete feature run')
            # Preserve the duration of each phase. Pytest console logs can contain
            # machine paths or transient fixture credentials and stay in the artifact.
            for item in archive.namelist():
                if re.fullmatch(rf'{suite}/round-\d+/(receipts.jsonl|selection.json)',item):
                    raw[item] = archive.read(item).decode()
            for number in range(1, reference['rounds'] + 1):
                for name in ('selection.json', 'receipts.jsonl'):
                    if not raw.get(f'{suite}/round-{number:02d}/{name}'):
                        raise ValueError('missing feature execution receipts')
        else:
            from cli_cases import CASES
            verify_control_inputs(run['head_sha'], [
                'crates/neocloud/benchmarks/features/cli_cases.py',
                'crates/neocloud/benchmarks/features/cli-in-container.sh',
                'crates/neoc/benchmarks/openresty/Dockerfile.openresty',
                'crates/neoc/benchmarks/openresty/openresty-rocks.txt',
            ])
            if (not read('cli/gate.json')['passed'] or reference['source'] != run['head_sha'] or
                    set(reference['cases']) != set(CASES) or reference['rounds'] < 3):
                raise ValueError('incomplete CLI calibration')
            for item in archive.namelist():
                if item.startswith('cli/') and item.endswith('trials.jsonl'):
                    raw[item] = archive.read(item).decode()
            if any(not raw.get(f'cli/{case}/trials.jsonl') for case in reference['cases']):
                raise ValueError('missing paired CLI samples')
    proof = {'run':run['html_url'], 'attempt':attempt, 'job':job['html_url'], 'source':run['head_sha'],
             'artifact_id':artifact['id'], 'artifact_digest':digest,
             'snapshot_sha256':hashlib.sha256(encoded).hexdigest()}
    output.mkdir(parents=True,exist_ok=True)
    (output / f'{suite}.json').write_bytes(encoded)
    hardware = {}
    for key, label in (('cpu_model', 'Model name'), ('cpu_count', 'CPU(s)'), ('architecture', 'Architecture')):
        value = re.search(rf'^{re.escape(label)}:[ \t]+(.+)$', provenance, re.M)
        if value:
            hardware[key] = value.group(1).strip()
    kernel = re.search(r'^Linux \S+ (\S+)', provenance, re.M)
    if kernel:
        hardware['kernel'] = kernel.group(1)
    if hardware:
        proof['runner_hardware'] = hardware
    if raw:
        capture = gzip.compress(json.dumps(raw, sort_keys=True).encode(),mtime=0)
        (output / f'{suite}.raw.json.gz').write_bytes(capture)
        proof['raw_sha256'] = hashlib.sha256(capture).hexdigest()
    (output / f'{suite}.source.json').write_text(json.dumps(proof,indent=2)+'\n')
    print(f'{suite}: {proof["job"]} at {proof["source"]}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=int)
    parser.add_argument('suite',choices=SUITES)
    parser.add_argument('--attempt', type=int, help='GitHub attempt containing the successful lane (default: latest)')
    parser.add_argument('--output',type=Path,default=HERE/'references')
    args = parser.parse_args()
    import_run(args.run, args.suite, args.output, args.attempt)
