#!/usr/bin/env python3
"""Compare the printed pages of the public books in two commands.

  page-images.py build STORE COMMAND...   keep the pages of every book
  page-images.py compare STORE_A STORE_B  list the pages that differ

COMMAND is the start of a command line: `postext-native`, or `bun
packages/postext-cli/src/main.ts`. It is called with `pdf BOOK -o FILE`.
JOBS sets how many books are built at once (6), and ONLY keeps the books
whose path has that text. Books already in STORE are kept: remove the
folder to build them again.

Pages are kept in colour at 72 dpi. A pixel differs when it is outside the
range of the 3 by 3 pixels around it in the other page, by more than 56 of
256 in a channel. So the smoothing of edges and shifts of one pixel do not
count. A page is listed from 13 such pixels, with the box around them.
Needs numpy, Pillow and `pdftoppm` (Poppler).
"""
import concurrent.futures as futures
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

import numpy as np
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
BOOKS = ROOT / "apps/web/public"
LIMIT, FEW = 56, 12


def books():
    only = os.environ.get("ONLY", "")
    found = sorted(str(p.relative_to(BOOKS)) for p in BOOKS.rglob("*.postext"))
    # The files of `designs` hold settings and no chapters.
    return [k for k in found if only in k and "designs/" not in k]


def kept(store, key):
    return pathlib.Path(store) / (key.replace("/", "_") + ".npz")


def build(store, command, key):
    out = kept(store, key)
    if out.exists():
        return key, None, 0
    with tempfile.TemporaryDirectory() as work:
        pdf = f"{work}/book.pdf"
        start = time.time()
        run = subprocess.run([*command, "pdf", str(BOOKS / key), "-o", pdf], capture_output=True, text=True, cwd=ROOT)
        spent = time.time() - start
        if run.returncode or not os.path.exists(pdf):
            return key, (run.stderr or run.stdout)[-300:], spent
        subprocess.run(["pdftoppm", "-r", "72", pdf, f"{work}/p"], check=True, capture_output=True)
        pages = [np.asarray(Image.open(p)) for p in sorted(pathlib.Path(work).glob("p*.ppm"))]
        np.savez_compressed(out, *pages)
    return key, None, spent


def around(page, least):
    """The least or the greatest value in the 3 by 3 pixels around each."""
    pad = np.pad(page, ((1, 1), (1, 1), (0, 0)), mode="edge")
    h, w = page.shape[:2]
    near = [pad[y : y + h, x : x + w] for y in range(3) for x in range(3)]
    return (np.min if least else np.max)(near, 0)


def compare(job):
    a, b, key = job
    a, b = kept(a, key), kept(b, key)
    if not a.exists() or not b.exists():
        return key, 0, [["missing"]]
    a, b = np.load(a), np.load(b)
    found = []
    if len(a.files) != len(b.files):
        found.append(["pages", len(a.files), len(b.files)])
    for n, name in enumerate(a.files[: len(b.files)], 1):
        p, q = a[name].astype(np.int16), b[name].astype(np.int16)
        if max(abs(p.shape[i] - q.shape[i]) for i in (0, 1)) > 1:
            found.append(["size", n, p.shape[:2], q.shape[:2]])
            continue
        h, w = min(p.shape[0], q.shape[0]), min(p.shape[1], q.shape[1])
        p, q = p[:h, :w], q[:h, :w]
        if np.abs(p - q).max() <= LIMIT:
            continue
        out = np.zeros((h, w), bool)
        for x, y in ((p, q), (q, p)):
            out |= ((x < around(y, True) - LIMIT) | (x > around(y, False) + LIMIT)).any(2)
        out[:2] = out[-2:] = False
        out[:, :2] = out[:, -2:] = False
        if out.sum() > FEW:
            y, x = np.where(out)
            found.append([int(out.sum()), n, *map(int, (x.min(), y.min(), x.max(), y.max()))])
    return key, len(a.files), found


def main():
    what, store, *rest = sys.argv[1:]
    if what == "build":
        pathlib.Path(store).mkdir(parents=True, exist_ok=True)
        with futures.ThreadPoolExecutor(int(os.environ.get("JOBS", 6))) as pool:
            rows = list(pool.map(lambda k: build(store, rest, k), books()))
        for key, error, _ in rows:
            if error:
                print("failed", key, error.strip())
        print(len(rows), "books,", round(sum(r[2] for r in rows), 1), "s of the command")
        return
    with futures.ProcessPoolExecutor() as pool:
        rows = list(pool.map(compare, [(store, rest[0], k) for k in books()], chunksize=4))
    for key, _, found in rows:
        if found:
            print(key, json.dumps(found))
    print(len(rows), "books,", sum(1 for r in rows if r[2]), "differ;", sum(r[1] for r in rows), "pages,",
          sum(len(r[2]) for r in rows), "differ")


if __name__ == "__main__":
    main()
