"""Compare trusted Word image controls, including the pixels behind each fallback.

Usage: python3 word-pictures.py reference-dir candidate-dir [reference.json candidate.json]
Requires Pillow for the test only. Run word-package.py separately for the review map.
"""
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
from zipfile import ZipFile

from PIL import Image

WP = '{http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing}'
PIC = '{http://schemas.openxmlformats.org/drawingml/2006/picture}'
A = '{http://schemas.openxmlformats.org/drawingml/2006/main}'
R = '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}'
SVG = '{http://schemas.microsoft.com/office/drawing/2016/SVG/main}'


def projection(doc):
    parts = {r.attrib['Id']: 'word/' + r.attrib['Target']
             for r in ET.fromstring(doc.read('word/_rels/document.xml.rels'))
             if r.attrib['Type'].endswith('/image')}
    pictures = []
    previews = set()
    for node in ET.fromstring(doc.read('word/document.xml')).iter():
        if node.tag not in (WP + 'anchor', WP + 'inline'):
            continue
        pic = node.find('.//' + PIC + 'pic')
        if pic is None:
            continue
        alt = node.find(WP + 'docPr').attrib
        geom = node.find(WP + 'extent').attrib
        bitmap = parts[pic.find('.//' + A + 'blip').attrib[R + 'embed']]
        extra = pic.find('.//' + SVG + 'svgBlip')
        svg = None
        if extra is not None:
            svg = parts[extra.attrib[R + 'embed']]
            previews.add(bitmap)
        crop = pic.find('.//' + A + 'srcRect')
        pictures.append((node.tag, alt, geom, pic.find('.//' + PIC + 'cNvPr').attrib,
                         bitmap, svg, None if crop is None else crop.attrib))
    names = {path for path in doc.namelist() if path.startswith('word/media/')}
    assert names == set(parts.values()), 'unrelated picture parts'
    return pictures, names, previews


def compare(original, candidate):
    totals = Counter()
    for control in sorted(original.glob('*.docx')):
        with ZipFile(control) as a, ZipFile(candidate / control.name) as b:
            pics, names, fallback = projection(a)
            assert projection(b) == (pics, names, fallback), control.name
            totals['packages'] += 1
            totals['drawings'] += len(pics)
            for path in sorted(names):
                old, new = a.read(path), b.read(path)
                if path not in fallback:
                    assert old == new, (control.name, path)
                    totals['identicalSourceParts'] += 1
                    continue
                totals['previews'] += 1
                totals['encodingDifferences'] += old != new
                with Image.open(BytesIO(old)) as left, Image.open(BytesIO(new)) as right:
                    assert left.format == right.format == 'PNG'
                    assert left.size == right.size, (control.name, path)
                    assert left.convert('RGBA').tobytes() == right.convert('RGBA').tobytes(), (control.name, path)
                    totals['identicalPixels'] += left.width * left.height
    assert totals['packages'] and totals['drawings'] and totals['previews']
    return totals


def warnings(filename):
    return {entry['id']: entry['warnings'] for entry in json.loads(Path(filename).read_text())['times']}


if __name__ == '__main__':
    result = compare(Path(sys.argv[1]), Path(sys.argv[2]))
    if len(sys.argv) > 3:
        reference, rust = map(warnings, sys.argv[3:5])
        assert reference == rust, 'warning differences'
        result['identicalWarningLists'] = len(rust)
    print(json.dumps(result, sort_keys=True))
