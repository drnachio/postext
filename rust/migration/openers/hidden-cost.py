"""Measure the same complete reviews in the pre- and post-#2633 readers."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
from statistics import median

from hidden import check, digest


def prepare(source, out, baseline):
    out.mkdir()
    with (out / 'requests').open('x') as dest:
        for line in (source / 'requests').read_text().splitlines():
            item = json.loads(line)
            key = item['id']
            if key not in baseline['errors']:
                data = (source / (key + '.docx')).read_bytes()
                src, recorded = baseline['inputs'][key]
                check(src == digest(item['chapters']), key, 'changed manuscript')
                check(recorded == sha256(data).hexdigest() or key.startswith('saved-'), key, 'changed package')
                (out / (key + '.docx')).write_bytes(data)
                print(line, file=dest)


def compare(folder, out, baseline):
    controls = baseline['inputs'].keys() - baseline['errors'].keys()
    check(len(controls) == 234, 'wrong control count')
    fields = ['p50', 'p95', 'p99', 'requests', 'bytes']
    jobs = ['before1', 'after1', 'after2', 'before2']
    values = {}
    files = {k: sha256((folder / (k + '.docx')).read_bytes()).hexdigest() for k in sorted(controls)}
    for job in jobs:
        rows = (folder / (job + '.jsonl')).read_text().splitlines()
        records = {r['id']: r for r in map(json.loads, rows)}
        check(len(rows) == len(controls) and records.keys() == controls, job, 'incomplete comparison')
        values[job] = {}
        for k in sorted(controls):
            r = records[k]
            check(digest(r['result']) == baseline['reports'][k], k, job, 'review changed')
            check(len(r['ms']) == 3 and sorted(r['ms']) == r['ms'], k, job, 'percentiles')
            values[job][k] = r['ms'] + [r['allocations'], r['requestedBytes']]
    summary = {}
    for reader in ('before', 'after'):
        a, b = [values[reader + n] for n in ('1', '2')]
        summary[reader] = [median((a[k][i] + b[k][i]) / 2 for k in controls) for i in range(len(fields))]
    report = dict(unit='ms', order=jobs, warmups=5, samples=101, fields=fields,
                  inputs=digest(files), summary=summary, timings=values)
    print(summary)
    if out:
        with out.open('x') as stream:
            json.dump(report, stream, separators=(',', ':'))
            stream.write('\n')


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('folder', type=Path)
    parser.add_argument('--prepare', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    baseline = json.loads((Path(__file__).parent.parent / 'results/heading-hidden-before.json').read_text())
    if args.prepare:
        prepare(args.prepare, args.folder, baseline)
    else:
        compare(args.folder, args.output, baseline)
