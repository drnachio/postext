"""Batch official PDF/A and PDF/UA machine checks, offline, one run per flavour.
Keep a record of every missed file or failed check. Passing is not a substitute
for reading-order, alt-text or screen-reader review.
"""
from collections import defaultdict
import json
from pathlib import Path
import re
import subprocess
import sys

source = Path(sys.argv[1])
root = Path(sys.argv[2])
command = sys.argv[3] if len(sys.argv) > 3 else 'verapdf'
jobs = defaultdict(list)
for row in map(json.loads, source.open()):
    path = root / (row['id'] + '.pdf')
    if not path.is_file():
        raise SystemExit(f'Missing file {path}')
    for flavour in row['flavours']:
        jobs[flavour].append(path)

failed = 0
total = 0
for flavour, paths in sorted(jobs.items()):
    proc = subprocess.run([command, '--format', 'text', '--flavour', flavour, *paths],
                          text=True, capture_output=True, timeout=600)
    lines = [s for s in proc.stdout.splitlines() if re.match(r'^(PASS|FAIL) ', s)]
    n = sum(s.startswith('PASS ') for s in lines)
    if len(lines) != len(paths) or proc.returncode not in (0, 1):
        print(proc.stdout[-500:], proc.stderr[-500:], file=sys.stderr)
        raise SystemExit(f'Invalid validator run for {flavour} ({len(paths)} files, {len(lines)} reports, exit {proc.returncode})')
    failed += len(paths) - n
    total += len(paths)
    names = [path.name for path in paths if not any(path.name in s and s.startswith('PASS ') for s in lines)]
    print(json.dumps(dict(profile=flavour, tests=len(paths), passed=n, failed=names)), flush=True)
if not total or failed:
    raise SystemExit(f'{failed} of {total} machine checks failed')
print(f'{total} machine checks passed', file=sys.stderr)
