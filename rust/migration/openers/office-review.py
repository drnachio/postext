"""Apply no-op and targeted edits after a third-party DOCX save."""
from argparse import ArgumentParser
import json
from pathlib import Path
from review import rewrite
from exchange import check, digest

BASE = Path(__file__).with_name('publication.json')
TITLE = ('First light', 'New light')
LEAD = ('Cape Verde', 'Cabo Verde')
BODY = ('Study the diagram.', 'Study the map.')


def cases(flow):
    source = json.loads(BASE.read_text())['markdown']
    for host in ('reference', 'direct'):
        for span in ('page', 'column'):
            for name in ('book', 'manuscript', 'facsimile', 'embedded'):
                attrs = flow or host == 'reference' or name in ('facsimile', 'embedded')
                ops = dict(unchanged=[], title=[TITLE], body=[BODY])
                if attrs:
                    ops.update(lead=[LEAD], together=[TITLE, LEAD, BODY])
                for edit, changes in ops.items():
                    expected = source
                    for old, new in changes:
                        expected = expected.replace(old, new, 1)
                    yield '-'.join([host, span, name, edit]), Path(host)/span/(name + '.docx'), changes, expected


def prepare(folder, proofs, flow):
    folder.mkdir()
    with (folder/'requests').open('x') as out:
        for key, path, changes, _ in cases(flow):
            package = rewrite(proofs/path, changes)
            check(package, 'missing text after save', path, key)
            (folder/(key + '.docx')).write_bytes(package)
            print(json.dumps(dict(id=key, chapters=[dict(
                id='body.md', title='', markdown=json.loads(BASE.read_text())['markdown'])])), file=out)


def measure(folder, flow):
    result = {}
    for host in ('wasm', 'native', 'direct', 'bare'):
        lines = (folder/(host + '.jsonl')).read_text().splitlines()
        by_key = {v['id']: v['result'] for v in map(json.loads, lines)}
        check(len(by_key) == len(lines) and set(by_key) == {c[0] for c in cases(flow)}, host)
        result[host] = by_key
    answers = {}
    for key, _, changes, expected in cases(flow):
        reply = result['direct'][key]
        for host, rows in result.items():
            r = rows[key]
            check(r['markdown'] == expected and r['changed'] == bool(changes), key, host, 'source', r['edits'])
            check(not r['diagnostics'] and len(r['edits']) == len(changes), key, host, r)
            check(reply == r, key, host, 'different report')
        answers[key] = digest(json.dumps(reply, ensure_ascii=False, sort_keys=True).encode())
    return dict(input=digest(BASE.read_bytes()), flow=flow, outcomes=answers)


def main():
    parser = ArgumentParser()
    parser.add_argument('folder', type=Path)
    for k in ('prepare', 'output', 'check'):
        parser.add_argument('--' + k, type=Path)
    parser.add_argument('--flow', action='store_true')
    args = parser.parse_args()
    if args.prepare:
        prepare(args.folder, args.prepare, args.flow)
        return
    report = measure(args.folder, args.flow)
    if args.check:
        check(report == json.loads(args.check.read_text()), 'changed results')
    if args.output:
        with args.output.open('x') as out:
            json.dump(report, out, indent=2)
            out.write('\n')
    print(len(report['outcomes']), 'reviews per reader after external save')


if __name__ == '__main__':
    main()
