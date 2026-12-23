"""Verify original and independently saved DOCX files plus one edit per input."""
from argparse import ArgumentParser
from io import BytesIO
import json
import re
from zipfile import ZipFile
from pathlib import Path

from box_returns import RUN, patched, same_map
from exchange import check, digest
from figure_returns import resource, rewrite
from proof_fit import BODY, FILES
from proof_returns import change_run

CASES = json.loads(Path(__file__).with_name('word-bidi.json').read_text())


def trial(path, name):
    """Edit a unique letter sequence, including on a later page."""
    source = CASES[name]['markdown']
    archive = path.read_bytes()
    if name in ('continued', 'columns'):
        old, new = 'land', 'wind'
        update = lambda run: run.replace(old, new)
        return change_run(archive, old, update), new.join(source.rsplit(old, 1))
    for old, new in [('Sea', 'Bay'), ('Mar', 'Ros'), ('Last', 'Near'), ('Island', 'Atoll'),
                     ('su', 'ru'), ('الشاطئ', 'الساحل'), ('המים', 'הים')]:
        if source.count(old) == 1:
            return patched(archive, [(old, new)]), source.replace(old, new)
    raise ValueError(name)


def boundaries(path, name):
    """Model the observed save and genuine corrections on either side."""
    if name == 'continued':
        start, left, right = 195, ('the', 'a'), ('headland.', 'harbour.')
    else:
        start, left, right = 118, ('on', 'over'), ('the', 'that')
    source = CASES[name]['markdown']
    archive = path.read_bytes()
    with ZipFile(path) as book:
        xml = book.read(BODY).decode()
        original_map = book.read('customXml/item1.xml')
    count = 0

    def change(m):
        nonlocal count
        index = count
        count += 1
        box = m[0]
        if index < copies:
            # Remove only the final, generated break, including a run
            # that an independent save annotated with direction.
            box = re.sub(r'<w:r>(?:<w:rPr>(?:(?!</w:rPr>).)*</w:rPr>)?<w:br/></w:r>'
                         r'(?=<w:bookmarkEnd [^>]*/></w:p></w:txbxContent>$)', '', box)
            runs = [r for r in RUN.finditer(box) if r[2].strip()]
            word = runs[-1]
            check(word[2] == left[0] and '<w:br' not in box[word.end():], name, word[2])
            value = a
        else:
            word = next(r for r in RUN.finditer(box) if r[2].strip())
            check(word[2] == right[0], name, word[2])
            value = b
        return box[:word.start(2)] + value + box[word.end(2):]

    copies = xml.count('<w:txbxContent>') // 2
    check(copies in (1, 2), name, copies)
    for i, j in ((0,0), (1,0), (0,1), (1,1)):
        a, b = left[i], right[j]
        count = 0
        body = re.sub(r'<w:txbxContent>.*?</w:txbxContent>', change, xml)
        check(count == copies * 2, count)
        s, e = start - len(left[0]), start + 1 + len(right[0])
        check(source[s:e] == left[0] + ' ' + right[0], source[s:e])
        data = rewrite(archive, body)
        with ZipFile(BytesIO(data)) as book:
            check(book.read('customXml/item1.xml') == original_map, 'map changed')
        yield f'{i}{j}', data, source[:s] + a + ' ' + b + source[e:], 'body' if i or j else 'clean'


def prepare(folder, out, edges):
    out.mkdir()
    wanted = {}
    with (out / 'requests').open('x') as stream:
        def add(key, name, data, expected, status):
            item = resource('catalog')
            item['placement'] = dict(position='here')
            chapter = dict(id='body.md', title='', markdown=CASES[name]['markdown'], resources=[item])
            (out / (key + '.docx')).write_bytes(data)
            print(json.dumps(dict(id=key, chapters=[chapter]), ensure_ascii=False), file=stream)
            wanted[key] = dict(archive=digest(data), after=expected, status=status)

        for host in ('wasm', 'direct'):
            for variant in FILES:
                for name, row in CASES.items():
                    if edges and name not in ('columns', 'continued'):
                        continue
                    key = f'{host}-{name}-{Path(variant).stem}'
                    original = folder / 'in' / (key + '.docx')
                    saved = folder / 'docx' / (key + '.docx')
                    same_map(original, saved)
                    if edges:
                        for tag, package in (('original', original), ('saved', saved)):
                            for label, data, target, status in boundaries(package, name):
                                add(f'{key}-{tag}-{label}', name, data, target, status)
                        continue
                    for tag, package in (('original', original), ('saved', saved)):
                        add(key + '-' + tag, name, package.read_bytes(), row['markdown'], 'clean')
                    revised, target = trial(original, name)
                    check(target != row['markdown'], key)
                    add(key + '-edit', name, revised, target, 'body')
    (out / 'wanted.json').write_text(json.dumps(wanted, indent=2, ensure_ascii=False) + '\n')
    print(len(wanted), 'review requests')


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--edges', action='store_true')
    args = parser.parse_args()
    prepare(args.folder, args.out, args.edges)
