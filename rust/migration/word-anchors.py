"""Audit the extent change in actual JS-produced facsimiles (#2631)."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import re
from zipfile import ZipFile


def require(ok, *message):
    if not ok:
        raise ValueError(message)


def blocks(xml):
    # Yield ranges instead of making a second copy of the largest stories.
    start = 0
    while (at := xml.find(b'<wp:anchor ', start)) >= 0:
        yield False, start, at
        end = xml.index(b'</wp:anchor>', at) + len(b'</wp:anchor>')
        yield True, at, end
        start = end
    yield False, start, len(xml)


def inspect(before, after):
    result = Counter()
    for (a, x1, x2), (b, y1, y2) in zip(blocks(before), blocks(after), strict=True):
        left, right = before[x1:x2], after[y1:y2]
        if left == right:
            continue
        require(a and b, 'change outside drawing')
        role = re.search(rb'<wp:docPr [^>]*name="ptx (heading|opener) \d+"', left)
        require(role and b'<w:jc w:val="left"/>' in left and b'<w:bidi' not in left, 'different object')
        old = re.search(rb'<wp:extent cx="(\d+)"', left)[1]
        new = re.search(rb'<wp:extent cx="(\d+)"', right)[1]
        require(int(old) < int(new), 'shrank a box')
        for tag in (b'wp:extent', b'a:ext'):
            prefix = b'<' + tag + b' cx="'
            require(left.count(prefix + old + b'"') == 1, 'unexpected transform', tag)
            left = left.replace(prefix + old + b'"', prefix + new + b'"')
        require(left == right, 'unrelated change', role[1])
        result[role[1].decode()] += 1
    return result


def compare(a, b):
    with ZipFile(a) as old, ZipFile(b) as new:
        require(old.namelist() == new.namelist(), a.name, 'parts')
        for k in old.namelist():
            if k != 'word/document.xml':
                require(old.read(k) == new.read(k), a.name, k)
        return inspect(old.read('word/document.xml'), new.read('word/document.xml'))


def audit(old, new):
    files = sorted(old.glob('*/formatted-??????.json'))
    require(len(files) == len(list(new.glob('*/formatted-??????.json'))), 'missing manifests')
    counts, books = Counter(), []
    for path in files:
        current = new / path.relative_to(old)
        require(path.read_bytes() == current.read_bytes(), 'different review manifest', path.name)
        record = json.loads(path.read_bytes())
        adjusted = compare(path.with_suffix('.docx'), current.with_suffix('.docx'))
        counts['books'] += 1
        if adjusted:
            counts['changed'] += 1
            counts.update(adjusted)
            books.append(dict(name=record['name'], **adjusted))
    return dict(summary=dict(counts), books=books)


def main():
    parser = ArgumentParser()
    parser.add_argument('old', type=Path)
    parser.add_argument('new', type=Path)
    parser.add_argument('--check', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    evidence = audit(args.old, args.new)
    print(evidence['summary'])
    require(evidence['summary']['books'] == 664, 'incomplete recording')
    if args.check:
        require(json.loads(args.check.read_text()) == evidence, 'different widths')
    if args.output:
        with args.output.open('x') as out:
            json.dump(evidence, out, indent=2, ensure_ascii=False)
            out.write('\n')


if __name__ == '__main__':
    main()
