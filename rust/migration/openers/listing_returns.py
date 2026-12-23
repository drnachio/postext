"""Preserve listing text across a change of editor or code font."""
from argparse import ArgumentParser
import json
from pathlib import Path

from box_returns import patched
from exchange import check, digest
from figure_returns import FILES, resource


def trials(markdown):
    yield 'clean', [], markdown, markdown, 'clean'
    yield 'outside', [('After', 'Later')], markdown, markdown.replace('After', 'Later'), 'applied'
    for name, value in [('word', 'sample'), ('symbol', 'a[2]*x_y'), ('literal', '$a$ ~~b~~')]:
        changes = [('needle', value)]
        wanted = markdown.replace(*changes[0])
        yield name, changes, markdown, wanted, 'applied'
        yield name + 'again', changes, wanted, wanted, 'clean'


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('hosts', type=Path)
    parser.add_argument('dest', type=Path)
    args = parser.parse_args()
    args.dest.mkdir()
    wanted = {}
    cases = json.loads(Path(__file__).with_name('listing-words.json').read_text())
    with (args.dest / 'requests').open('x') as out:
        for case, row in cases.items():
            for file in FILES:
                archive = (args.hosts / 'wasm' / case / file).read_bytes()
                check(archive == (args.hosts / 'native' / case / file).read_bytes(), case, file)
                for key, changes, live, expected, status in trials(row['markdown']):
                    name = '-'.join([case, file[:-5], key])
                    content = patched(archive, changes) if changes else archive
                    (args.dest / (name + '.docx')).write_bytes(content)
                    chapter = dict(id='body.md', title='', markdown=live, resources=[resource('catalog')])
                    print(json.dumps(dict(id=name, chapters=[chapter]), ensure_ascii=False), file=out)
                    wanted[name] = dict(archive=digest(content), after=expected, status=status)
    (args.dest / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'revision inputs')


if __name__ == '__main__':
    main()
