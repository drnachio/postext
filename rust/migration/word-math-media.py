"""Inspect standalone SVGs and compare Word's PNG equation previews strictly.

Use word-host.mjs --equations --raster. The two writers can use different
glyph outlines and encodings. Do not ignore a missing or blank drawing.
"""
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import runpy
import sys
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from PIL import Image, ImageChops

projection = runpy.run_path(str(Path(__file__).with_name('word-pictures.py')))['projection']
MATH = '{http://www.w3.org/1998/Math/MathML}'
SVG = '{http://www.w3.org/2000/svg}'


def compare(source, target):
    totals = Counter()
    for path in sorted(source.glob('*-facsimile.docx')):
        with ZipFile(path) as a, ZipFile(target / path.name) as b:
            drawings, parts, previews = projection(a)
            if projection(b) != (drawings, parts, previews):
                raise ValueError(f'{path.name}: inconsistent picture parts or anchors')
            totals['packages'] += 1
            totals['drawings'] += len(drawings)
            for name in sorted(parts - previews):
                left, right = ET.fromstring(a.read(name)), ET.fromstring(b.read(name))
                if left.tag != SVG + 'svg' or right.tag != left.tag or right.find('.//' + SVG + 'path') is None:
                    raise ValueError(f'{path.name}: missing vector drawing in {name}')
                annotation = right.find('.//' + MATH + 'annotation')
                if (right.get('role') != 'math' or annotation is None or
                        annotation.get('encoding') != 'application/x-tex' or
                        not annotation.text or annotation.text != right.get('aria-label')):
                    raise ValueError(f'{path.name}: missing MathML or source in {name}')
                totals['semanticParts'] += 1
            for name in sorted(previews):
                with Image.open(BytesIO(a.read(name))) as left, Image.open(BytesIO(b.read(name))) as right:
                    if left.size != right.size or left.format != 'PNG' or right.format != 'PNG':
                        raise ValueError(f'{path.name}: inconsistent preview extent in {name}')
                    src, dst = left.convert('RGBA'), right.convert('RGBA')
                    if not src.getbbox() or not dst.getbbox():
                        raise ValueError(f'{path.name}: empty preview in {name}')
                    totals['previews'] += 1
                    if src.tobytes() == dst.tobytes():
                        totals['identical'] += 1
                    else:
                        extrema = ImageChops.difference(src, dst).getextrema()
                        print(json.dumps(dict(id=path.stem, part=name, channelMax=[hi for lo, hi in extrema])))
    if not totals['drawings'] or not totals['semanticParts'] or not totals['previews']:
        raise ValueError('empty equation controls')
    print(json.dumps(totals), file=sys.stderr)
    return int(totals['previews'] != totals['identical'])


if __name__ == '__main__':
    sys.exit(compare(Path(sys.argv[1]), Path(sys.argv[2])))
