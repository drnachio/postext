#!/usr/bin/env python3
"""Compare Rust web builds against the same recorded Sandbox workloads.

    python3 rust/migration/sandbox/measure-wasm.py FIRST.wasm SECOND.wasm

Use the recordings from run.mjs. The working tree must be built for reference
comparisons. The loader, fonts, host and inputs stay the same between builds.
"""
import gzip
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

COMPARE = Path(__file__).with_name('compare.mjs')
EDITIONS = ('senales.es', 'openstax-fisica.en', 'don-quijote.es',
            'kokoro.ja', 'pepper-carrot.ar', 'postext-guide.es')


def measure(tmp, edition, module):
    output = tmp / 'result.jsonl.gz'
    subprocess.run(['node', COMPARE, edition, output, module], check=True)
    stats = json.loads((tmp / 'result.times.json').read_text())
    rows = stats['builds']
    if not rows or any(b.get('reason') for b in rows):
        raise SystemExit(f'{edition} has a missing or non-native build in {module}')
    digest = hashlib.sha256()
    with gzip.open(output, 'rb') as written:
        for chunk in iter(lambda: written.read(1024 * 1024), b''):
            digest.update(chunk)
    return dict(edition=edition, wasm=str(module), builds=len(rows),
                load=stats['loadMs'], total=sum(b['ms'] for b in rows),
                peak=stats['peakMB'], digest=digest.hexdigest())


def main(modules):
    if len(modules) < 2 or len(set(modules)) != len(modules):
        raise SystemExit(__doc__)
    results, expected = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        for turn in range(2):
            for i, edition in enumerate(EDITIONS):
                for module in (modules if (i + turn) % 2 == 0 else modules[::-1]):
                    row = measure(Path(tmp), edition, module)
                    print(json.dumps(row), flush=True)
                    key = (row['builds'], row['digest'])
                    if expected.setdefault(edition, key) != key:
                        raise SystemExit(f'{edition} produced different records with {module}')
                    results.append(row)
    for module in modules:
        rows = [r for r in results if r['wasm'] == str(module)]
        print(json.dumps(dict(wasm=str(module), size=module.stat().st_size,
                              builds=sum(r['builds'] for r in rows),
                              loadMedianMs=statistics.median(r['load'] for r in rows),
                              buildTotalMs=sum(r['total'] for r in rows),
                              maxRssMiB=max(r['peak'] for r in rows))))


if __name__ == '__main__':
    main([Path(arg).resolve(strict=True) for arg in sys.argv[1:]])
