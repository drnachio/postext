"""Check the art region of the Markdown plates in pdf-vector.mjs.

Take the original JS host, the previous CPU-rendered Rust PDFs and the
candidate PDFs as separate inputs. Keep missing art and clipping errors
visible even where both structural checks and profile validators pass.
"""
import json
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
        print(json.dumps(results))
        assert np.any(c != 255), name
        if name.startswith('76-') and '--require-reuse' in sys.argv[4:]:
            assert results['candidate'] == dict(pages=8, forms=1, images=0)


if __name__ == '__main__':
    dirs = list(map(Path, sys.argv[1:4]))
    cases = list(map(json.loads, (dirs[0] / 'cases.ndjson').open()))
    assert cases
    for case in cases:
        report(case, dirs)
