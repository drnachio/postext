"""Audit labels, MathML and uncontracted Nemeth against both original hosts."""
from argparse import ArgumentParser
import json
from pathlib import Path
from mixed import check, digest
from proof_context import contexts
from proof_geometry import logical, rows


def project(folder, name):
    items = rows(folder / (name + '-context.jsonl'))
    check([(r['tex'], r['display']) for r in items] == list(contexts()), name)
    return [logical(row) for row in items]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('probe')
    parser.add_argument('--require', action='store_true')
    for name in ['before', 'output', 'check']:
        parser.add_argument('--' + name, type=Path)
    args = parser.parse_args()
    original, node, direct = [project(args.folder, h) for h in ('wasm', 'native', args.probe)]
    check(original == node, 'original hosts')
    changes = {i: [k for k in a if a[k] != b[k]] for i, (a, b) in enumerate(zip(original, direct, strict=True))
               if a != b}
    result = dict(inputs=digest(list(contexts())), reference=digest(original), direct=digest(direct),
                  cases=len(original), complete=len(original)-len(changes),
                  fields={k: len(original) - sum(k in c for c in changes.values())
                          for k in original[0]}, different={str(k): v for k, v in changes.items()})
    print(result['cases'], result['complete'], result['fields'])
    if args.before:
        old = json.loads(args.before.read_text())
        for field in ('inputs', 'reference'):
            check(result[field] == old[field], field)
    if args.require:
        check(not changes, changes)
        check(all(r['braille'] and not r['unknownMacros'] and not r['error'] for r in direct), 'incomplete')
    if args.check:
        check(json.loads(args.check.read_text()) == result, 'capture mismatch')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
