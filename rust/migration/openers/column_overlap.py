"""Cross-check the note row in two independently captured projections."""
from argparse import ArgumentParser
import json
from pathlib import Path
from mixed import check, digest, read


def overlap(root, notes, direct, bare):
    # The switches select output fields. Compare every input consumed
    # by layout itself, including resources, font faces and the edit.
    for client in ('wasm', 'native'):
        columns = read(root / client / 'mixed-inputs.jsonl')
        detailed = read(notes / client / 'mixed-inputs.jsonl')
        for mode in ('flow', 'legacy'):
            key = mode + '/note'
            a = columns['columns/' + key]
            b = detailed['notes/' + key]
            check(a.pop('key') == 'columns/' + key and b.pop('key') == 'notes/' + key, key)
            check(a['inspectMixed'].pop('inspectContent') is True and b.pop('inspectNotes') is True, key)
            check(a == b, (key, 'input'))
    result = {}
    for host in ('wasm/mixed-results.jsonl', 'native/mixed-results.jsonl', direct, bare):
        columns, detailed = (read(folder / host) for folder in (root, notes))
        for mode in ('flow', 'legacy'):
            key = mode + '/note'
            a = columns['columns/' + key]['control']
            b = detailed['notes/' + key]['control']
            check(len(a) == len(b) == 2, key)
            for op, body, state in zip(('open', 'edit'), a, b, strict=True):
                item = key + '/' + op
                check(len(state['notes']) == len(state['areas']) == 1, item)
                note, = state['notes']
                check(note['id'] == 'n' and note['index'] == state['citers']['n'], item)
                check([line['text'] for line in note['lines']] == ['1\u2002At the coast.'], item)
                # The original Rust column projection walks all page
                # fragments. Identify the extra row by its entire payload.
                if host in (direct, bare):
                    expected = {k: note[k] for k in ('page', 'column', 'index', 'lines')}
                    check(body['rows'].pop() == dict(expected, kind='paragraph', marker=None, generated=False), item)
                check(body == {k: v for k, v in state.items() if k not in ('citers', 'notes', 'areas')},
                      (item, 'body'))
                check(result.setdefault(item, state) == state, (item, 'complete projection'))
    return {k: dict(complete=digest(v), note=v['notes'][0], area=v['areas'][0]) for k, v in result.items()}


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('columns', type=Path)
    parser.add_argument('notes', type=Path)
    parser.add_argument('direct', help='file name shared by the two Cargo captures')
    parser.add_argument('bare', help='file name shared by the two WASM captures')
    for name in ('output', 'check'):
        parser.add_argument('--' + name, type=Path)
    args = parser.parse_args()
    result = overlap(args.columns, args.notes, args.direct, args.bare)
    print(len(result), 'common states on four hosts')
    if args.check:
        check(result == json.loads(args.check.read_text()), args.check)
    if args.output:
        with args.output.open('x') as out:
            json.dump(result, out, sort_keys=True, indent=2)
            out.write('\n')
