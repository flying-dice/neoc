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

import ratio_gate

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SIDES = ('neoc', 'openresty')
MAX_CALLS = 250_000
MANIFEST = HERE / 'module_cases.json'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def shell(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def validate_comparator(name, comparator):
    for field in ('provider', 'api', 'source', 'limits'):
        if not isinstance(comparator.get(field), str) or not comparator[field].strip():
            raise ValueError(f'{name}: missing comparator {field}')
    if not comparator['source'].startswith('https://'):
        raise ValueError(f'{name}: cite the upstream API or researched alternative')
    if comparator.get('kind') not in ('native', 'module', 'unmatched'):
        raise ValueError(f'{name}: unknown comparator kind')
    if comparator.get('parity') not in ('matched', 'partial', 'unmatched'):
        raise ValueError(f'{name}: unknown feature verdict')
    if type(comparator.get('timed')) is not bool or (comparator['timed'] and
            (comparator['kind'] == 'unmatched' or comparator['parity'] == 'unmatched')):
        raise ValueError(f'{name}: an unmatched operation cannot establish performance parity')


def sides(row):
    return SIDES if row['comparator']['timed'] else ('neoc',)


def cases():
    manifest = json.loads(MANIFEST.read_text())
    rows = manifest['cases']
    if not rows or len({r['id'] for r in rows}) != len(rows):
        raise ValueError('empty matrix or duplicate workload id')
    for row in rows:
        if not row['id'].startswith(row['module'] + '/'):
            raise ValueError(row['id'])
        validate_comparator(row['id'], row.get('comparator', {}))
        for side in sides(row):
            source = HERE / row[side]['fixture']
            if not source.is_file() or not row[side]['case']:
                raise ValueError(f'Invalid {side} workload: {row["id"]}')
    return manifest


def inventory(matrix):
    registrations = {line.split()[0] for line in shell(
        'python3', str(HERE.parent / 'modules/run.py'), 'list').splitlines()}
    covered = {row['module'] for row in matrix['cases']}
    paired = {row['module'] for row in matrix['cases'] if row['comparator']['timed']}
    gaps = {row['module'] for row in matrix['gaps']}
    if covered & gaps or registrations != covered | gaps:
        raise ValueError(f'inventory differs from registrations: {sorted(registrations ^ (covered | gaps))}, '
                         f'ambiguous: {sorted(covered & gaps)}')
    return {'registered_modules': sorted(registrations), 'paired_modules': sorted(paired),
            'workloads': [r['id'] for r in matrix['cases'] if r['comparator']['timed']],
            'neoc_only': [r['id'] for r in matrix['cases'] if not r['comparator']['timed']], 'gaps': matrix['gaps']}


def bad_report(report):
    if (report.get('schema') != 1 or report.get('errors') or not isinstance(report.get('cases'), dict)
            or not (report['cases'] or report.get('neoc_only'))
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
    for name, row in report.get('neoc_only', {}).items():
        if name in report['cases'] or not row['fixture'] or len(row['samples']) != report['rounds']:
            return f'{name}: invalid standalone samples'
        if any(type(sample.get(k)) is not int or sample[k] <= 0
               for sample in row['samples'] for k in ('iterations', 'neoc_ns')):
            return f'{name}: invalid standalone timing'
    return None


def metrics(row):
    pairs = row['pairs']
    return {
        'neoc_ns_per_call': median(p['neoc_ns'] / p['iterations'] for p in pairs),
        'openresty_ns_per_call': median(p['openresty_ns'] / p['iterations'] for p in pairs),
        'paired_cost_ratio': median(p['neoc_ns'] / p['openresty_ns'] for p in pairs),
    }


def build_inputs():
    # These files define installed dependencies, fixture data and external services.
    names = ('Dockerfile.openresty', 'openresty-rocks.txt', 'generate_inputs.py', 'compose.yaml', 'upstream.py')
    return {name: sha((HERE / name).read_bytes()) for name in names}


def fixture_id(case, files=None):
    if files is None:
        files = {side: ('bench.luau' if side == 'neoc' else 'bench.lua', sha(driver(case, side).encode()))
             for side in sides(case)}
    # Explanatory prose does not change an executed fixture.
    execution = {k: v for k, v in case.items() if k != 'comparator'}
    return sha(json.dumps([execution, files], sort_keys=True).encode())


def assess(comparator, result, fixture, compatible):
    if not comparator['timed']:
        return 'no comparable timing', {}
    if not compatible or not result or result['fixture'] != fixture:
        return 'pending calibration', {}
    values = metrics(result)
    ratio = values['paired_cost_ratio']
    if ratio < 0.85:
        return 'neoc faster', values
    if ratio > 1.15:
        return 'neoc slower', values
    return 'within 15%', values


def standby_cost(row):
    return median(s['neoc_ns'] / s['iterations'] for s in row['samples'])


def write_table(reference, out):
    report = json.loads(reference.read_text())
    if error := bad_report(report):
        raise ValueError(error)
    compatible = report['control'].get('inputs') == build_inputs()
    with out.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.writer(stream, lineterminator='\n')
        writer.writerow(['library', 'workload', 'feature parity', 'comparison scope', 'provider kind',
                         'OpenResty provider or researched alternative', 'API', 'upstream source', 'performance parity',
                         'paired trials', 'neoc ns per call', 'OpenResty ns per call', 'paired cost ratio (neoc/OpenResty)',
                         'dependency', 'measurement source'])
        for case in cases()['cases']:
            name = case['id']
            comparator = case['comparator']
            fixture = fixture_id(case)
            result = report['cases'].get(name)
            status, values = assess(comparator, result, fixture, compatible)
            neoc_only = report.get('neoc_only', {}).get(name)
            solo = neoc_only and compatible and neoc_only['fixture'] == fixture
            neo = standby_cost(neoc_only) if solo else values.get('neoc_ns_per_call')
            writer.writerow([case['module'], name, comparator['parity'], comparator['limits'], comparator['kind'],
                             comparator['provider'], comparator['api'], comparator['source'], status,
                             len(result['pairs']) if values else 0, round(neo, 3) if neo is not None else '',
                             round(values['openresty_ns_per_call'], 3) if values else '',
                             round(values['paired_cost_ratio'], 3) if values else '', case.get('dependency'),
                             report['source'] if values or solo else ''])


def ratio_check(report):
    """Label each paired module workload's neoc/OpenResty ratio (see ratio_gate). No story criterion names a module
    workload yet, so none can fail the lane: they are reported until the internal-module rollout adds criteria. The
    self-baseline comparison in grade() stays report-only."""
    return ratio_gate.grade_ratios({name: metrics(row)['paired_cost_ratio'] for name, row in report['cases'].items()},
                                   gated=set())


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
    current_solo, previous_solo = current.get('neoc_only', {}), previous.get('neoc_only', {})
    if current_solo.keys() != previous_solo.keys():
        return failures + ['standalone case set changed; calibrate the new matrix']
    for name, row in current_solo.items():
        old = previous_solo[name]
        if row['fixture'] != old['fixture']:
            failures.append(f'{name}: changed standalone workload')
        elif standby_cost(row) > standby_cost(old) * (1 + tolerance):
            failures.append(f'{name}: standalone neoc cost exceeded tolerance')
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
def containers(neoc_image, resty_image, work, cpus, network, environment):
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
        with containers(args.neoc_image, args.resty_image, work, args.cpus, args.network, args.env) as (ids, digest):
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
                          'recipe_sha256': sha((HERE / 'Dockerfile.openresty').read_bytes()), 'inputs': build_inputs()},
                      'source': shell('git', 'rev-parse', 'HEAD', cwd=ROOT), 'rounds': args.rounds,
                      'topology': topology, 'topology_profile': {
                          'files': topology.get('files', {}),
                          'services': {k:{f:v for f,v in spec.items() if f != 'image_id'}
                                       for k,spec in topology.get('services', {}).items()}},
                      'run_id': os.getenv('GITHUB_RUN_ID'), 'attempt': os.getenv('GITHUB_RUN_ATTEMPT'),
                      'repository': os.getenv('GITHUB_REPOSITORY'), 'runner_image': os.getenv('ImageVersion'),
                      'neoc_binary_sha256': digest, 'openresty_image_id': shell('docker','image','inspect',
                          '--format','{{.Id}}',args.resty_image), 'gaps': matrix['gaps'], 'cases': {}, 'neoc_only': {}, 'errors': {}}
            save()
            for row in rows:
                name = row['id']
                try:
                    files = {}
                    engines = sides(row)
                    for side in engines:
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
                        times = [sample(side, count) for side in engines]
                        if max(times) >= 3_000_000 or count >= limit:
                            count = max(1,min(limit, round(count * min(40_000_000/min(times), 200_000_000/max(times)))))
                            break
                        count = min(limit, count * 16)
                    pairs = []
                    for i in range(args.rounds):
                        order = engines if i % 2 == 0 else engines[::-1]
                        pair = {'first': order[0], 'iterations': count}
                        for side in order:
                            pair[side + '_ns'] = sample(side, count)
                        pairs.append(pair)
                    identity = fixture_id(row, files)
                    if row['comparator']['timed']:
                        report['cases'][name] = {'fixture': identity, 'pairs': pairs}
                        print(name, metrics(report['cases'][name]), flush=True)
                    else:
                        report['neoc_only'][name] = {'fixture': identity, 'samples': pairs}
                        print(name, 'standalone neoc ns/call', standby_cost(report['neoc_only'][name]), flush=True)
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
              f"{len(summary['workloads'])} paired workloads; {len(summary['neoc_only'])} neoc-only workloads")
        return 0
    if args.action == 'run':
        if args.rounds < 3:
            p.error('use at least three rounds')
        return record(args)
    if not 0 <= args.tolerance < 1:
        p.error('tolerance must be in [0, 1)')
    current = json.loads(args.current.read_text())
    failures = grade(current, json.loads(args.baseline.read_text()),args.tolerance)
    if not bad_report(current):
        ratios = ratio_check(current)
        ratio_gate.announce('modules', ratios)
        failures += ratio_gate.problems(ratios)
    for line in failures:
        print(line)
    return int(bool(failures))


if __name__ == '__main__':
    raise SystemExit(main())
