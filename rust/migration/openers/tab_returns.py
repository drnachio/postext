"""Replay authored callout attributes, generated labels and title soft wraps."""
from argparse import ArgumentParser
import json
from pathlib import Path

from box_returns import patched
from exchange import check, digest
from figure_returns import FILES, resource
from word_tabs import CASES, STATEMENTS, projection


def changes(case, source, fields, fixed):
    yield 'clean', [], source, source, 'clean'
    tail = ('After', 'Later')
    after = source.replace(*tail)
    check(after != source, case)
    yield 'body', [tail], source, after, 'applied'
    if fixed:
        if 'label="Plan A"' in source:
            yield 'label', [('Plan A', 'Guide B'), tail], source, after, 'generated'
        if case in ('missing', 'statement'):
            word = 'Information' if case == 'missing' else 'Theorem'
            yield 'auto', [(word, 'Review'), tail], source, after, 'generated'
    for i, (role, word, _, at, _, _) in enumerate(fields):
        def trial(key, old, new, result, status='applied', live=source):
            return key + str(i), [(old, new), tail], live, result.replace(*tail), status

        if role.startswith('style:'):
            yield trial('auto', word, 'Review', source, 'generated')
            continue
        data = source.encode('utf-16-le')
        a, b = 2 * at[0], 2 * at[1]
        raw = data[a:b].decode('utf-16-le')

        def value(text):
            return (data[:a] + text.encode('utf-16-le') + data[b:]).decode('utf-16-le')

        if case == 'narrow':
            check(word.replace('\n', '') == raw, case, word, raw)
            for before, to in [('Three', 'Seven'), ('coast', 'beach'), ('bay', 'sea')]:
                yield trial(before, before, to, value(raw.replace(before, to)))
            yield trial('cross', 'coast', 'beach}', source, 'callout-syntax')
            continue
        if word != raw:
            check(fixed and case in ('upper', 'sharp') and word == raw.upper().replace('SS', 'ß'), case)
            yield trial('last', 'COAST', 'BAY', value(raw.replace('coast', 'BAY')))
            if case == 'sharp':
                yield trial('sharp', 'ß', 'x', value(raw.replace('ß', 'x')))
            else:
                yield trial('first', 'THE', 'OUR', value(raw.replace('The', 'OUR')))
        yield trial('change', word, 'North', value('North'))
        yield trial('clear', word, '', value(''))
        yield trial('brace', word, 'Shore}', source, 'callout-syntax')
        if case == 'emoji':
            yield trial('pair', '🦉 coast', '🍋 coast', value(raw.replace('🦉', '🍋')))
        if case in ('title', 'same', 'upper', 'sharp', 'both', 'cards', 'repeat', 'first'):
            local = value('Local')
            yield trial('stale', word, 'North', local, 'changed-since-export', local)
            prefix = 'My 🦉.\n\n'
            yield trial('shift', word, 'North', prefix + value('North'), live=prefix + source)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('direct', type=Path)
    parser.add_argument('dest', type=Path)
    parser.add_argument('--host-only', action='store_true', help='freeze the original 1.x return paths')
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    writers = [('host', args.hosts / 'wasm')]
    if not args.host_only:
        writers.append(('direct', args.direct))
    with (args.dest / 'requests').open('x') as out:
        for writer, root in writers:
            for case, row in CASES.items():
                if case in STATEMENTS:
                    continue
                for file in FILES:
                    path = root / case / file
                    fields = projection(path)['titles']
                    book = path.read_bytes()
                    for key, edits, live, expected, status in changes(case, row['markdown'], fields, file == FILES[2]):
                        name = '-'.join([writer, case, file[:-5], key])
                        archive = patched(book, edits, mapped=case == 'repeat' and key not in ('label', 'body')) if edits else book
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
