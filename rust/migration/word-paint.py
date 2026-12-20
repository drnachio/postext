"""Independent DOCX rendering comparison. Render both directories with
the same LibreOffice installation and separate profiles before running."""
import argparse
import json
from pathlib import Path
from collections import Counter
import fitz
import numpy as np


def page_text(page):
    return ' '.join(page.get_text().split())


def compare(a, b, index):
    result = dict(page=index + 1, sameText=page_text(a) == page_text(b),
                  sameSize=a.rect == b.rect)
    if not result['sameSize']:
        return result
    def rgb(p):
        return np.frombuffer(p.get_pixmap(dpi=144, alpha=False).samples,
                             dtype=np.uint8).reshape((-1, 3)).astype(np.int16)
    d = np.abs(rgb(a) - rgb(b))
    result.update(changed=int(np.count_nonzero(d.max(axis=1))),
                  over16=int(np.count_nonzero(d.max(axis=1) > 16)),
                  maximum=int(d.max()), rmse=round(float(np.mean((d / 255.)**2)**.5), 7))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cases', type=Path)
    parser.add_argument('control', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--exact-pixels', action='store_true')
    parser.add_argument('--flow', action='store_true')
    args = parser.parse_args()
    counts = Counter()
    for c in map(json.loads, args.cases.open()):
        if args.flow and c['variant'] == 'facsimile':
            continue
        f = c['id'] + '.pdf'
        with fitz.open(args.control / f) as a, fitz.open(args.candidate / f) as b:
            counts['documents'] += 1
            counts['pageCount'] += len(a) != len(b)
            pages = [compare(a[i], b[i], i) for i in range(min(len(a), len(b)))]
            counts['pages'] += len(pages)
            counts['size'] += sum(not x['sameSize'] for x in pages)
            counts['text'] += sum(not x['sameText'] for x in pages)
            counts['pixels'] += sum(x.get('changed', 0) > 0 for x in pages)
            print(json.dumps(dict(id=c['id'], control=len(a), candidate=len(b), pages=pages)))
    import sys
    print(json.dumps(counts), file=sys.stderr)
    return int(not counts['pages'] or any(counts[k] for k in ('pageCount', 'size', 'text'))
               or args.exact_pixels and counts['pixels'] > 0)


if __name__ == '__main__':
    raise SystemExit(main())
