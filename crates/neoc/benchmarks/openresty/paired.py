#!/usr/bin/env python3
"""Time validated Luau and OpenResty workloads inside matched Linux containers."""
import argparse
from contextlib import contextmanager
import csv
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SIDES = ('neoc', 'openresty')
MAX_CALLS = 250_000
MANIFEST = HERE / 'module_cases.json'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def shell(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def cases():
    manifest = json.loads(MANIFEST.read_text())
    rows = manifest['cases']
    if not rows or len({r['id'] for r in rows}) != len(rows):
        raise ValueError('empty matrix or duplicate workload id')
    for row in rows:
        if not row['id'].startswith(row['module'] + '/'):
            raise ValueError(row['id'])
        for side in SIDES:
            source = HERE / row[side]['fixture']
            if not source.is_file() or not row[side]['case']:
                raise ValueError(f'Invalid {side} workload: {row["id"]}')
    return manifest


def inventory(matrix):
    registrations = {line.split()[0] for line in shell(
        'python3', str(HERE.parent / 'modules/run.py'), 'list').splitlines()}
    paired = {row['module'] for row in matrix['cases']}
    gaps = {row['module'] for row in matrix['gaps']}
    if paired & gaps or registrations != paired | gaps:
        raise ValueError(f'inventory differs from registrations: {sorted(registrations ^ (paired | gaps))}, '
                         f'ambiguous: {sorted(paired & gaps)}')
    return {'registered_modules': sorted(registrations), 'paired_modules': sorted(paired),
            'workloads': [r['id'] for r in matrix['cases']], 'gaps': matrix['gaps']}


def bad_report(report):
    if (report.get('schema') != 1 or report.get('errors') or not report.get('cases')
            or not report.get('runner') or not report.get('control') or report.get('rounds', 0) < 3):
        return 'incomplete measurements or invalid profile'
    for name, row in report['cases'].items():
        pairs = row['pairs']
        if len(pairs) != report['rounds'] or not row['fixture']:
            return f'{name}: missing measurements'
        for i, sample in enumerate(pairs):
            if (sample['first'] != SIDES[i % 2] or any(type(sample[k]) is not int or sample[k] <= 0
                    for k in ('iterations', 'neoc_ns', 'openresty_ns'))):
                return f'{name}: invalid pair'
    return None


def metrics(row):
    pairs = row['pairs']
    return {
        'neoc_ns_per_call': median(p['neoc_ns'] / p['iterations'] for p in pairs),
        'openresty_ns_per_call': median(p['openresty_ns'] / p['iterations'] for p in pairs),
        'paired_cost_ratio': median(p['neoc_ns'] / p['openresty_ns'] for p in pairs),
    }


def write_table(reference, out):
    report = json.loads(reference.read_text())
    if error := bad_report(report):
        raise ValueError(error)
    with out.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.writer(stream, lineterminator='\n')
        writer.writerow(['library', 'workload', 'paired trials', 'neoc ns per call',
                         'OpenResty ns per call', 'paired cost ratio (neoc/OpenResty)',
                         'dependency', 'comparison notes'])
        for case in cases()['cases']:
            result = report['cases'].get(case['id'])
            values = metrics(result) if result else {}
            writer.writerow([case['module'], case['id'], len(result['pairs']) if result else 0,
                             *(round(values[key], 3) if result else '' for key in
                               ('neoc_ns_per_call', 'openresty_ns_per_call', 'paired_cost_ratio')),
                             case.get('dependency'), case.get('note')])


def grade(current, previous, tolerance=0.15):
    for report in (current, previous):
        problem = bad_report(report)
        if problem:
            return [problem]
    for key in ('schema', 'runner', 'control', 'rounds', 'topology_profile'):
        if current.get(key) != previous.get(key):
            return [f'incompatible {key}']
    if current['cases'].keys() != previous['cases'].keys():
        return ['case set changed; calibrate the new matrix']
    failures = []
    for name, row in current['cases'].items():
        old = previous['cases'][name]
        if row['fixture'] != old['fixture']:
            failures.append(f'{name}: changed workload')
            continue
        now, before = metrics(row), metrics(old)
        for key in ('neoc_ns_per_call', 'paired_cost_ratio'):
            change = now[key] / before[key] - 1
            if change > tolerance:
                failures.append(f'{name}: {key} increased {change:.1%}')
        drift = now['openresty_ns_per_call'] / before['openresty_ns_per_call'] - 1
        if abs(drift) > tolerance:
            failures.append(f'{name}: OpenResty control moved {drift:+.1%}; investigate runner variance')
    return failures


COMMON = """
local function measure()
    local found
    for _, row in ipairs(rows) do
        if row[1] == case_name then
            assert(not found, "duplicate case " .. case_name)
            found = row
        end
    end
    assert(found, "missing case " .. case_name)
    local run, expected = found[2], found[3]
    for i = 1, 8 do assert(run() == expected, case_name) end
    local last
    local start = begin_time()
    for i = 1, iterations do last = run() end
    local elapsed = elapsed_ns(start)
    assert(last == expected, case_name)
    print(string.format("BENCH_NS %.0f", elapsed))
end
local ok, reason = pcall(measure)
if cleanup then cleanup() end
assert(ok, reason)
"""
TIMERS = {
    'neoc': """
local iterations = assert(tonumber(_NEOC_ARGS[1]))
local time = require("std:time")
local begin_time = time.now
local function elapsed_ns(start) return start:elapsed():as_nanos() end
""",
    'openresty': """
local iterations = assert(tonumber(arg[1]))
local ffi = require("ffi")
ffi.cdef[[struct bench_ts { long sec; long nsec; }; int clock_gettime(int, struct bench_ts *);]]
local t = ffi.new("struct bench_ts[1]")
local function begin_time()
    assert(ffi.C.clock_gettime(1, t) == 0)
    return tonumber(t[0].sec) * 1e9 + tonumber(t[0].nsec)
end
local function elapsed_ns(start) return begin_time() - start end
""",
}


def driver(row, side):
    entry = row[side]
    source = (HERE / entry['fixture']).read_text()
    return ('local function fixture()\n' + source + '\nend\nlocal rows, cleanup = fixture()\n'
            + 'local case_name = ' + json.dumps(entry['case']) + '\n' + TIMERS[side] + COMMON)


@contextmanager
def containers(neoc_image, resty_image, work, cpus, network, environment, docker_volume):
    ids = []
    try:
        original = shell('docker', 'create', neoc_image)
        ids.append(original)
        shell('docker', 'cp', original + ':/usr/local/bin/neoc', str(work / 'neoc'))
        binary_sha = sha((work / 'neoc').read_bytes())
        engines = {}
        for side in SIDES:
            options = ['--cpus=2', '--cpuset-cpus=' + cpus, '--memory=2g', '--memory-swap=2g',
                       '--workdir=/tmp', '--entrypoint=/bin/sleep']
            if docker_volume:
                if not re.fullmatch(r'neocbench-[0-9]+_engine-socket', docker_volume):
                    raise ValueError('expected the disposable Compose engine volume')
                options += ['--mount',f'type=volume,src={docker_volume},dst=/var/run/neoc-engine',
                            '--env','DOCKER_HOST=unix:///var/run/neoc-engine/docker.sock']
            if network:
                options += ['--network', network]
            for var in environment:
                options += ['--env', var]
            cid = shell('docker', 'run', '-d', *options, resty_image, 'infinity')
            ids.append(cid)
            engines[side] = cid
        shell('docker', 'cp', str(work / 'neoc'), engines['neoc'] + ':/tmp/neoc')
        yield engines, binary_sha
    finally:
        for cid in reversed(ids):
            subprocess.run(['docker', 'rm', '-f', cid], stdout=subprocess.DEVNULL, check=False)


def record(args):
    matrix = cases()
    rows = [r for r in matrix['cases'] if not args.case or r['id'] in args.case]
    if not rows or set(args.case or []) - {r['id'] for r in rows}:
        raise ValueError('unknown case selection')
    if args.out.exists():
        raise ValueError('choose a fresh output file')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    def save():
        tmp = args.out.with_suffix('.tmp')
        tmp.write_text(json.dumps(report, indent=2) + '\n')
        tmp.replace(args.out)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        with containers(args.neoc_image, args.resty_image, work, args.cpus, args.network, args.env, args.docker_socket_volume) as (ids, digest):
            def inside(side, *cmd):
                return shell('docker', 'exec', ids[side], *cmd)
            resty = '/usr/local/openresty/bin/resty'
            software = inside('openresty', 'sh', '-ec',
                'openresty -V 2>&1; dpkg-query -W; if command -v luarocks >/dev/null; then luarocks list --porcelain; fi')
            profile = {'profile': args.profile, 'arch': inside('neoc', 'uname', '-m'),
                       'cpu_model': inside('neoc', 'sh', '-c', "awk -F': ' '/model name|Processor|CPU part/{print $2;exit}' /proc/cpuinfo"),
                       'cpuset': args.cpus, 'cpu_limit': 2, 'memory_bytes': 2147483648}
            topology = json.loads(os.environ.get('NEOC_BENCH_TOPOLOGY', '{}'))
            report = {'schema': 1, 'runner': profile, 'control': {'software_sha256': sha(software.encode()),
                          'recipe_sha256': sha((HERE / 'Dockerfile.openresty').read_bytes())},
                      'source': shell('git', 'rev-parse', 'HEAD', cwd=ROOT), 'rounds': args.rounds,
                      'topology': topology, 'topology_profile': {
                          'files': topology.get('files', {}),
                          'services': {k:{f:v for f,v in spec.items() if f != 'image_id'}
                                       for k,spec in topology.get('services', {}).items()}},
                      'run_id': os.getenv('GITHUB_RUN_ID'), 'attempt': os.getenv('GITHUB_RUN_ATTEMPT'),
                      'repository': os.getenv('GITHUB_REPOSITORY'), 'runner_image': os.getenv('ImageVersion'),
                      'neoc_binary_sha256': digest, 'openresty_image_id': shell('docker','image','inspect',
                          '--format','{{.Id}}',args.resty_image), 'gaps': matrix['gaps'], 'cases': {}, 'errors': {}}
            save()
            for row in rows:
                name = row['id']
                try:
                    files = {}
                    for side in SIDES:
                        data = driver(row, side).encode()
                        path = work / ('bench.luau' if side == 'neoc' else 'bench.lua')
                        path.write_bytes(data)
                        files[side] = (path.name, sha(data))
                        shell('docker','cp',str(path),ids[side]+':/tmp/'+path.name)
                    grants = ','.join(dict.fromkeys([row['module'], 'std:time', *row['neoc'].get('grants', [])]))
                    resty_flags = ['--main-conf','thread_pool bench threads=2;'] if row.get('worker_thread_pool') else []
                    def sample(side, iterations):
                        cmd = (['/tmp/neoc','run','--no-prompt','--allow',grants,files[side][0],'--']
                               if side == 'neoc' else [resty,*resty_flags,files[side][0]])
                        p = subprocess.run(['docker','exec',ids[side],*cmd,str(iterations)],
                                           capture_output=True, text=True, timeout=120)
                        timings = re.findall(r'^BENCH_NS (\d+)$', p.stdout, re.M)
                        if p.returncode or len(timings) != 1 or ' panicked at ' in p.stderr:
                            raise ValueError(f'{side} exit {p.returncode}: {p.stderr[-1600:]}')
                        if row.get('stderr_marker') and p.stderr.count(row['stderr_marker']) != iterations + 8:
                            raise ValueError(f'{side}: missing emitted events')
                        elapsed = int(timings[0])
                        if elapsed < 1:
                            raise ValueError(f'{side}: timer produced a zero-length sample')
                        return elapsed
                    limit = row.get('max_iterations', MAX_CALLS)
                    count = 1
                    while True:
                        times = [sample(side, count) for side in SIDES]
                        if max(times) >= 3_000_000 or count >= limit:
                            count = max(1,min(limit, round(count * min(40_000_000/min(times), 200_000_000/max(times)))))
                            break
                        count = min(limit, count * 16)
                    pairs = []
                    for i in range(args.rounds):
                        order = SIDES if i % 2 == 0 else SIDES[::-1]
                        pair = {'first': order[0], 'iterations': count}
                        for side in order:
                            pair[side + '_ns'] = sample(side, count)
                        pairs.append(pair)
                    identity = sha(json.dumps([row, files],sort_keys=True).encode())
                    report['cases'][name] = {'fixture':identity, 'pairs':pairs}
                    print(name,metrics(report['cases'][name]), flush=True)
                except (ValueError, subprocess.SubprocessError) as exc:
                    # Only publish diagnostics from these controlled public test fixtures.
                    report['errors'][name] = str(exc)
                    print(name, str(exc), flush=True)
                save()
    return int(bool(bad_report(report)))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    subs = p.add_subparsers(dest='action', required=True)
    inventory_cmd = subs.add_parser('inventory')
    inventory_cmd.add_argument('--out', type=Path)
    table = subs.add_parser('table', help='publish median per-call times from an accepted reference')
    table.add_argument('reference', type=Path)
    table.add_argument('--out', type=Path, required=True)
    r = subs.add_parser('run')
    r.add_argument('--neoc-image', required=True)
    r.add_argument('--resty-image', required=True)
    r.add_argument('--profile', required=True)
    r.add_argument('--cpus', default='0,1')
    r.add_argument('--rounds', type=int, default=7)
    r.add_argument('--network')
    r.add_argument('--docker-socket-volume')
    r.add_argument('--env', action='append', default=[])
    r.add_argument('--case', action='append')
    r.add_argument('--out', type=Path, required=True)
    g = subs.add_parser('check')
    g.add_argument('current',type=Path)
    g.add_argument('baseline',type=Path)
    g.add_argument('--tolerance',type=float,default=.15)
    args = p.parse_args()
    if args.action == 'table':
        write_table(args.reference, args.out)
        return 0
    if args.action == 'inventory':
        summary = inventory(cases())
        if args.out:
            args.out.write_text(json.dumps(summary, indent=2) + '\n')
        print(f"{len(summary['paired_modules'])}/{len(summary['registered_modules'])} modules have paired cases; "
              f"{len(summary['workloads'])} paired workloads; {len(summary['gaps'])} explicit gaps")
        return 0
    if args.action == 'run':
        if args.rounds < 3:
            p.error('use at least three rounds')
        return record(args)
    if not 0 <= args.tolerance < 1:
        p.error('tolerance must be in [0, 1)')
    failures = grade(json.loads(args.current.read_text()), json.loads(args.baseline.read_text()),args.tolerance)
    for line in failures:
        print(line)
    return int(bool(failures))


if __name__ == '__main__':
    raise SystemExit(main())
