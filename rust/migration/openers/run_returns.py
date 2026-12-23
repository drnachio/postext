"""Exchange Word corrections to run-in statements, proofs and plain controls."""
from argparse import ArgumentParser
import json
from pathlib import Path

from box_returns import patched
from exchange import check, digest
from figure_returns import FILES, resource

CASES = {k: v for k, v in json.loads(Path(__file__).with_name('word-tabs.json').read_text()).items()
         if k.startswith(('run', 'mark', 'literal'))}


def changes(case, fixed, source, writer):
    yield 'clean', [], source, source, 'clean'
    tail = ('After', 'Later')
    yield 'next', [tail], source, source.replace(*tail), 'body'
    old, new = {
        'runSimple': ('I', 'X'),
        'runWide': ('In-', 'Out-') if fixed else ('Inside', 'Outside'),
        'runMatch': ('Lemma 1 and', 'Theorem 2 and'),
        'runEmoji': ('🦉', '🍋'),
        'markEmoji': ('🦉', '🍋'),
        'markBold': ('proof.', 'test!'),
        'literal': ('Lemma 1.', 'Lemma 2.'),
    }.get(case, ('Inside', 'Within'))
    body = (old, new)
    after = source.replace('Inside', 'Outside') if old == 'In-' else source.replace(old, new)
    check(after != source, case)
    yield 'body', [body], source, after, 'body'
    if not fixed:
        if 'coast' in source:
            yield 'title', [('coast', 'shore')], source, source.replace('coast', 'shore'), 'title'
        return
    if case.startswith('run'):
        label = 'Proof' if case == 'runProof' else 'Lemma'
        # An independently painted label can have no review bookmark.
        mode = 'unmapped' if writer == 'direct' and case == 'runList' else 'generated'
        edit = ('1', '9') if case not in ('runProof', 'runMatch') else (label, 'Claim')
        if case == 'runMatch':
            edit = ('Lemma\u00a01', 'Lemma\u00a09')
        yield 'name', [(label, 'Theorem') if case != 'runMatch' else edit], source, source, mode
        yield 'before', [(label, 'New ' + label) if case != 'runMatch'
                         else ('Lemma\u00a01', 'New Lemma\u00a01')], source, source, mode
        yield 'count', [edit], source, source, mode
        if 'coast' in source:
            yield 'note', [('coast', 'bay')], source, source, mode
        yield 'both', [edit, body], source, after, mode + '-body'
        if case == 'run':
            yield 'first', [('Inside', 'Ashore')], source, source.replace('Inside', 'Ashore'), 'body'
            yield 'insert', [('Inside', 'Now inside')], source, source.replace('Inside', 'Now inside'), 'body'
            yield 'prepend', [('Inside', 'New Inside')], source, source.replace('Inside', 'New Inside'), 'body'
            prefix = 'Local 🦉.\n\n'
            yield 'shifted', [body], prefix + source, prefix + after, 'body'
            live = source.replace('Inside', 'Current')
            yield 'conflict', [body, tail], live, live.replace(*tail), 'changed-since-export'
            yield 'stale', [edit, tail], live, live.replace(*tail), 'generated-body'
    if case.startswith('mark') or case == 'runProof':
        for name, value in [('change', 'x'), ('drop', ''), ('add', '✓!')]:
            yield name, [('✓', value)], source, source, 'generated'
        yield 'proof', [('✓', 'x'), body], source, after, 'generated-body'
        if case in ('mark', 'markList', 'runProof'):
            yield 'final', [('Inside.', 'Inside!')], source, source.replace('Inside.', 'Inside!'), 'body'


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('dest', type=Path)
    parser.add_argument('--detached', action='store_true', help='host labels with a generated target')
    parser.add_argument('--native-detached', action='store_true', help='both writers map the detached label')
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    with (args.dest / 'requests').open('x') as out:
        for writer, root in [('host', args.hosts / 'wasm'), ('direct', args.direct)]:
            for case, row in CASES.items():
                source = row['markdown']
                for file in FILES:
                    book = (root / case / file).read_bytes()
                    for key, edits, live, expected, status in changes(case, file == FILES[2], source, writer):
                        name = '-'.join([writer, case, file[:-5], key])
                        explicit = args.native_detached or (args.detached and writer == 'host')
                        if explicit and case == 'runList' and file == FILES[2]:
                            status = status.replace('generated', 'reported').replace('unmapped', 'reported')
                        archive = patched(book, edits) if edits else book
                        (args.dest / (name + '.docx')).write_bytes(archive)
                        picture = resource('catalog')
                        picture['placement'] = dict(position='here')
                        chapter = dict(id='body.md', title='', markdown=live, resources=[picture])
                        print(json.dumps(dict(id=name, chapters=[chapter]), ensure_ascii=False), file=out)
                        wanted[name] = dict(archive=digest(archive), after=expected, status=status)
    (args.dest / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    main()
