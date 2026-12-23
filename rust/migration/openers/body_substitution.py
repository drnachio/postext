"""Test whether adding room to a Word frame reveals hidden text in print."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import re
from unicodedata import normalize
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import fitz

from bidi_pages import BODY, BOX, CASES, check, digest, inspect, printout


def letters(text):
    return Counter(c for c in normalize('NFKC', text) if not c.isspace())


def inside(box):
    return b'<w:br/>' in box and re.search(rb'name="ptx (body|list|quote) ', box)


def variants(source, output, prepare):
    # Test each proposed treatment in isolation on the same packages.
    if prepare:
        output.mkdir()
    expected = set()
    for path in sorted(source.glob('*-facsimile.docx')):
        with ZipFile(path) as book:
            xml = book.read(BODY)
            for tag in ('none', 'tall', 'wider', 'exact'):
                def box(m):
                    if not inside(m[0]):
                        return m[0]
                    if tag == 'none':
                        return m[0].replace(b'wrap="square"', b'wrap="none"')
                    if tag == 'exact':
                        return m[0].replace(b'<a:noAutofit/>', b'<a:normAutofit/>')
                    field, points = (b'cy', 15) if tag == 'tall' else (b'cx', 12)
                    return re.sub(rb' ' + field + rb'="(\d+)"',
                                  lambda v: b' ' + field + b'="' + str(int(v[1])+12700*points).encode() + b'"', m[0])
                modified = BOX.sub(box, xml)
                if modified == xml:
                    continue
                target = output / (tag + '-' + path.name)
                expected.add(target)
                if prepare:
                    with ZipFile(target, 'x') as changed:
                        for part in book.namelist():
                            changed.writestr(part, modified if part == BODY else book.read(part))
                else:
                    with ZipFile(target) as copy:
                        check(book.namelist() == copy.namelist(), target, 'changed package parts')
                        for part in book.namelist():
                            value = modified if part == BODY else book.read(part)
                            check(copy.read(part) == value, target, part, 'unexpected treatment')
    check(expected == set(output.glob('*.docx')) and len(expected) == 120, 'unexpected trial count')


def ink(file, bottoms, right):
    with fitz.open(file) as document:
        page_ink = []
        visible = ''
        outside = 0
        beyond = 0
        for p, bottom in zip(document, bottoms, strict=True):
            visible += p.get_text()
            pixels = p.get_pixmap(dpi=144, alpha=False, colorspace=fitz.csRGB)
            data = pixels.samples
            page_ink.append(digest(data))
            # Ignore a half point at the enclosing frame boundary.
            skip = (round(2 * bottom) + 1) * pixels.width * 3
            outside += len(data[skip:].translate(None, bytes(range(200, 256)))) // 3
            # Retain exact horizontal overshoot on white controls.
            stop = min(pixels.width, round(2 * right) + 1) * 3
            stride = pixels.width * 3
            pale = bytes(range(200, 256))
            beyond += sum(len(data[y+stop:y+stride].translate(None, pale)) for y in range(0, len(data), stride)) // 3
        return letters(visible), outside, beyond, page_ink


def projected_text(xml):
    story = ET.fromstring(xml)
    return letters(''.join(n.text or '' for a in story.findall('.//{*}anchor')
                           for n in a.findall('.//{*}txbxContent//{*}t')))


def check_one(files, trials, host, case):
    name = f'{host}-{case}-facsimile'
    path = files/'in'/(name + '.docx')
    with ZipFile(path) as z:
        story = z.read(BODY)
    if not any(map(inside, BOX.findall(story))):
        return None
    boxes = inspect(path)['frames']
    limits = [(b['box'][1] + b['box'][3]) / 12700 for b in boxes]
    bottoms = limits if case == 'continued' else [max(limits)]
    right = max((b['box'][0] + b['box'][2]) / 12700 for b in boxes)
    words = projected_text(story)
    result = dict(document=words.total())
    for tag in ('original', 'embedded', 'none', 'tall', 'wider', 'exact'):
        if tag in ('original', 'embedded'):
            pdf = files/'pdf'/(name.replace('facsimile', 'embedded' if tag == 'embedded' else 'facsimile') + '.pdf')
        else:
            pdf = trials/'pdf'/(tag + '-' + name + '.pdf')
        printed, outside, beyond, rasters = ink(pdf, bottoms, right)
        result[tag] = dict(missing=(words-printed).total(), extra=(printed-words).total(),
                           below=outside, beyond=beyond, ink=rasters, pen=printout(pdf)['pen'])
        if tag == 'embedded':
            check(printed == words, name, 'embedded print differs from story')
    return result


def compare(files, trials):
    results = {}
    for case in CASES:
        left, right = [check_one(files, trials, host, case) for host in ('wasm', 'direct')]
        if left is None:
            check(right is None, case)
            continue
        if left != right:
            print('print difference', case, [k for k in left if left[k] != right[k]])
        results[case] = left
        if right != left:
            results[case + '-direct'] = right
    return results


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('office', type=Path)
    parser.add_argument('trials', type=Path)
    parser.add_argument('--prepare', action='store_true')
    parser.add_argument('--output', type=Path)
    parser.add_argument('--check', type=Path)
    args = parser.parse_args()
    variants(args.office/'in', args.trials/'in', args.prepare)
    if args.prepare:
        return
    results = compare(args.office, args.trials)
    for tag in ('original', 'embedded', 'none', 'tall', 'wider', 'exact'):
        print(tag, {key: sum(r[tag][key] > 0 for r in results.values()) for key in ('missing','extra','below','beyond')})
    data = dict(dpi=144, office=(args.office/'version').read_text().split()[1], pymupdf=fitz.VersionBind,
                results=results)
    if args.check:
        check(data == json.loads(args.check.read_text()), 'print evidence changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(data, indent=2, allow_nan=False), file=out)


if __name__ == '__main__':
    main()
