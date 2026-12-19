"""Compare every public citation result and optionally its independent Markdown inputs.

The sources subcommand exports only a list of relative Markdown filenames
and the requested style and rendering options for each cookbook selection.
"""
from argparse import ArgumentParser
import itertools
import json
from pathlib import Path
import sys


def load(path):
    with path.open(encoding='utf-8') as stream:
        for line in stream:
            yield json.loads(line)


def sources(path):
    for row in load(path):
        record = {
            'name': row['name'],
            'sources': row['sources'],
            'options': {k: v for k, v in row['options'].items() if k != 'items'},
        }
        print(json.dumps(record, ensure_ascii=False))


def compare(expected, actual, markdown):
    cases = refs = cites = entries = 0
    for a, b in itertools.zip_longest(load(expected), load(actual)):
        if a is None or b is None or a['name'] != b['name']:
            raise SystemExit(f'Case sequence differs at record {cases}')
        if 'error' in b:
            raise SystemExit(f"{a['name']} failed with {b['error']}")
        pairs = [('result', a['result'], b['result'])]
        if markdown:
            for k, v in [('items', a['options']['items']), ('clusters', a['clusters']), ('ids', a['ids'])]:
                pairs.append((k, v, b['inputs'][k]))
            refs += len(a['options']['items'])
        for key, left, right in pairs:
            if left != right:
                print(json.dumps(dict(name=a['name'], field=key, expected=left, actual=right),
                                 ensure_ascii=False), file=sys.stderr)
                raise SystemExit(1)
        cases += 1
        cites += len(a['result']['citations'])
        entries += len(a['result']['bibliography']['entries'])
    if not cases:
        raise SystemExit('Empty citation control')
    print(f'{cases} matching cases, {cites} citations, {entries} entries'
          + (f', {refs} independently parsed records' if markdown else ''))


if __name__ == '__main__':
    args = ArgumentParser(description=__doc__)
    sub = args.add_subparsers(dest='operation', required=True)
    sub.add_parser('sources').add_argument('host', type=Path)
    check = sub.add_parser('compare')
    check.add_argument('host', type=Path)
    check.add_argument('native', type=Path)
    check.add_argument('--markdown', action='store_true')
    spec = args.parse_args()
    if spec.operation == 'sources':
        sources(spec.host)
    else:
        compare(spec.host, spec.native, spec.markdown)
