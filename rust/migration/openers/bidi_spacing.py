"""Verify the exact effect of proof gaps and tracking on Word content."""
from argparse import ArgumentParser
from pathlib import Path
import re
from zipfile import ZipFile

from bidi_pages import BODY, CASES, FILES, check, inspect, prints

RUN = re.compile(rb'<w:r><w:rPr>((?:(?!</w:rPr>).)*)</w:rPr><w:t xml:space="preserve">([^<]*)</w:t></w:r>')
SPACING = re.compile(rb'<w:spacing w:val="(-?\d+)"/>')
TARGETS = {('title', FILES[1]): (0, 6237)}
TARGETS.update({(k, FILES[0]): (-2, 0) for k in ('startHang', 'endHang', 'centredHang')})


def expand(xml):
    # Compare every property and every character even when the writer
    # splits a run or coalesces neighbours with identical properties.
    position = 0
    units = []
    for m in RUN.finditer(xml):
        plain = xml[position:m.start()]
        if plain:
            units.append((plain, None, 0))
        space = SPACING.search(m[1])
        props = SPACING.sub(b'', m[1])
        units.extend((props, c, int(space[1]) if space else 0) for c in m[2].decode())
        position = m.end()
    units.append((xml[position:], None, 0))
    return units


def blanks(before, after, key):
    with ZipFile(before) as a, ZipFile(after) as b:
        check(a.namelist() == b.namelist(), key)
        check([n for n in a.namelist() if a.read(n) != b.read(n)] == [BODY], key, 'unrelated part')
        x, y = expand(a.read(BODY)), expand(b.read(BODY))
    count = 0
    for left, right in zip(x, y, strict=True):
        if left != right:
            check(left[:2] == right[:2] and left[1] == ' ', key, 'unrelated change')
            check((left[2], right[2]) == TARGETS[key], key, 'unexpected spacing')
            count += 1
    check(count > 0, key)
    return count


def compare(before, after):
    for h in ('wasm', 'native', 'direct', 'directw'):
        differences = {}
        for case in CASES:
            for file in FILES:
                a, b = [root/h/case/file for root in (before, after)]
                if a.read_bytes() != b.read_bytes():
                    check(h.startswith('direct') and (case, file) in TARGETS, case, h, file)
                    differences[case, file] = blanks(a, b, (case, file))
                if h == 'direct':
                    first, second = [inspect(after/folder/case/file) for folder in ('wasm', h)]
                    for p, q in zip(first['frames'], second['frames'], strict=True):
                        if p['box'] != q['box']:
                            check(case == 'title' and p['role'] == q['role'] == 'callout', case, p, q)
                            check([x - y for x,y in zip(p['box'], q['box'], strict=True)] ==
                                  [25400, 0, -25400, 0], case, 'title inset', p, q)
        if h.startswith('direct'):
            check(differences.keys() == TARGETS.keys(), h, differences)
        print(h, len(differences), 'changed packages,', sum(differences.values()), 'blank advances')


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('after', type=Path)
    parser.add_argument('--office', type=Path)
    args = parser.parse_args()
    compare(args.before, args.after)
    if args.office:
        report = prints(args.office, args.after)
        for f in FILES:
            check(not any(report[f]['different'].values()), f, report[f]['different'])
