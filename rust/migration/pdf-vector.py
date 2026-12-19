"""Check the art region of the Markdown plates in pdf-vector.mjs.

Take the original JS host, the previous CPU-rendered Rust PDFs and the
candidate PDFs as separate inputs. Keep missing art and clipping errors
visible even where both structural checks and profile validators pass.
"""
import json
from math import hypot
from pathlib import Path
import sys

import fitz
import numpy as np


def art(page):
    # Plate is 252 by 126 pt and follows the configured 24 pt top inset.
    pix = page.get_pixmap(matrix=fitz.Matrix(4, 4), clip=fitz.Rect(24, 24, 276, 150), alpha=False)
    assert (pix.width, pix.height, pix.n) == (1008, 504, 3)
    return np.frombuffer(pix.samples, dtype=np.uint8).reshape((pix.height, pix.width, 3)).astype(np.float32)


def compare(a, b):
    delta = np.abs(a - b)
    maximum = delta.max(axis=2)
    return dict(changed=int((maximum > 0).sum()), over16=int((maximum > 16).sum()),
                max=int(maximum.max()), rmse=round(float(np.sqrt(np.mean(delta ** 2))) / 255, 7))


def objects(doc):
    forms = {r[0] for page in doc for r in page.get_xobjects()}
    images = {r[0] for page in doc for r in page.get_images()}
    return dict(pages=len(doc), forms=len(forms), images=len(images))


def samples(number, images):
    # Analytical values at interior SVG locations. The source rectangle of
    # both gradients starts at (10,5), width 180 and height 90. Its object
    # coordinates are normalized independently on the two axes.
    checks = []

    def sample(x, y, expected):
        rgb = {k: v[int(y * 5.04), int(x * 5.04)].astype(int).tolist() for k, v in images.items()}
        error = max(abs(a - b) for a, b in zip(expected, rgb['candidate']))
        checks.append(dict(point=[x, y], expected=expected, **rgb, error=error))

    if number in (77, 87):
        blue = [round(.43 * a + .57 * b) for a, b in zip([24, 71, 177], [212, 237, 241])]
        sample(80, 50, blue)
        sample(140, 50, blue)
    if number in (80, 81):
        for x, y in [(30, 40), (80, 50), (140, 50), (130, 50), (165, 54), (102, 74)]:
            if number == 80:
                t = ((x - 10) / 180 * .95 + (y - 5) / 90 * .2) / (.95 ** 2 + .2 ** 2)
            else:
                t = hypot((x - 100) / 90, (y - 50) / 45)
            if t <= .35:
                a, b, weight = (30, 58, 138), (235, 86, 30), t / .35
            else:
                a, b, weight = (235, 86, 30), (96, 165, 250), (t - .35) / .65
            sample(x, y, [round(i + (j - i) * weight) for i, j in zip(a, b)])
    if number == 83:
        sample(30, 40, [193, 62, 80])
        sample(80, 50, [212, 237, 241])
        sample(140, 50, [24, 71, 177])
    if number == 84:
        sample(30, 40, [255] * 3)
        sample(80, 50, [203, 104, 80])
    if number == 88:
        sample(30, 40, [193, 62, 80])
        sample(140, 50, [24, 71, 177])
    return checks


def report(case, sources):
    name = case['id'] + '.pdf'
    with fitz.open(sources[0] / name) as host, fitz.open(sources[1] / name) as old, fitz.open(sources[2] / name) as new:
        assert len(host) == len(old) == len(new) > 0, name
        results = dict(id=case['id'], host=objects(host), raster=objects(old), candidate=objects(new))
        # Verify every reused placement against the first one.
        a, b, c = art(host[0]), art(old[0]), art(new[0])
        for page in range(1, len(new)):
            for pdf, first in [(host, a), (old, b), (new, c)]:
                assert np.array_equal(first, art(pdf[page])), (name, page)
        results.update(hostToRaster=compare(a, b), hostToCandidate=compare(a, c), rasterToCandidate=compare(b, c))
        results['samples'] = samples(int(name.split('-')[0]), dict(host=a, raster=b, candidate=c))
        print(json.dumps(results))
        if '--check-samples' in sys.argv[4:]:
            for observation in results['samples']:
                assert observation['error'] <= 4, (name, observation)
        assert np.any(c != 255), name
        if name.startswith('76-') and '--require-reuse' in sys.argv[4:]:
            assert results['candidate'] == dict(pages=8, forms=1, images=0)


if __name__ == '__main__':
    dirs = list(map(Path, sys.argv[1:4]))
    cases = list(map(json.loads, (dirs[0] / 'cases.ndjson').open()))
    assert cases
    for case in cases:
        report(case, dirs)
