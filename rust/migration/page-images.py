#!/usr/bin/env python3
r"""Compare the printed pages of 1.x and the native engine.

For the public books, in two commands:

  page-images.py build STORE COMMAND...   keep the pages of every book
  page-images.py compare STORE_A STORE_B  list the pages that differ

COMMAND is the start of a command line: `postext-native`, or `bun
packages/postext-cli/src/main.ts`. It is called with `pdf BOOK -o FILE`.
JOBS sets how many books are built at once (6), and ONLY keeps the books
whose path has that text. Books already in STORE are kept: remove the
folder to build them again.

For the composed pages of `tree/picture-cases.mjs`, in one command from the
root of the repository:

  POSTEXT_NAMED_FONTS=FACES POSTEXT_LETTER_DIST=packages/postext/dist \
    python3 rust/migration/page-images.py cases OUT [MORE]

It writes the requests, has both engines print them with the same font files
(`tree/print.mjs` and the example `case_pages`), and lists the pages that
differ. OUT keeps the PDFs, and in `differ/` a picture of each of those
pages: 1.x, native, and what differs in red. MORE is a file of
`tree/composed-cases.mjs`, or one of `random/documents.py` (`*.jsonl`).
NATIVE names a program already built from the example. Remove OUT to print
again. FACES is explained in `openers/faces.mjs`.

Pages are read in colour, books at 72 dpi and cases at 144 dpi. A pixel
differs when it is outside the range of the 3 by 3 pixels around it in the
other page, by more than 56 of 256 in a channel (24 for cases). So the
smoothing of edges and shifts of one pixel do not count. A page is listed
from 13 such pixels, with the box around them.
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
LIMIT, FINE, FEW = 56, 24, 12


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


def apart(p, q, limit):
    """The pixels of two pages of one size that differ."""
    p, q = p.astype(np.int16), q.astype(np.int16)
    out = np.zeros(p.shape[:2], bool)
    if np.abs(p - q).max() <= limit:
        return out
    for x, y in ((p, q), (q, p)):
        out |= ((x < around(y, True) - limit) | (x > around(y, False) + limit)).any(2)
    out[:2] = out[-2:] = False
    out[:, :2] = out[:, -2:] = False
    return out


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
        p, q = a[name], b[name]
        if max(abs(p.shape[i] - q.shape[i]) for i in (0, 1)) > 1:
            found.append(["size", n, p.shape[:2], q.shape[:2]])
            continue
        h, w = min(p.shape[0], q.shape[0]), min(p.shape[1], q.shape[1])
        out = apart(p[:h, :w], q[:h, :w], LIMIT)
        if out.sum() > FEW:
            y, x = np.where(out)
            found.append([int(out.sum()), n, *map(int, (x.min(), y.min(), x.max(), y.max()))])
    return key, len(a.files), found


def pages(pdf, work):
    subprocess.run(["pdftoppm", "-r", "144", pdf, f"{work}/p"], check=True, capture_output=True)
    files = sorted(pathlib.Path(work).glob("p*.ppm"))
    read = [np.asarray(Image.open(p)) for p in files]
    for file in files:
        file.unlink()
    return read


def look(job):
    """The pages of one case that differ, and a picture of each."""
    out, n = job
    old, new = out / f"1x/{n}.pdf", out / f"native/{n}.pdf"
    if not old.exists() or not new.exists():
        return 0, [] if old.exists() == new.exists() else ["only " + ("1.x" if old.exists() else "native")]
    with tempfile.TemporaryDirectory() as work:
        a, b = pages(old, work), pages(new, work)
    found = [] if len(a) == len(b) else [f"{len(a)} pages in 1.x and {len(b)} here"]
    for page, (p, q) in enumerate(zip(a, b), 1):
        if p.shape != q.shape:
            found.append(f"page {page} is {p.shape[1::-1]} in 1.x and {q.shape[1::-1]} here")
            continue
        off = apart(p, q, FINE)
        if off.sum() <= FEW:
            continue
        y, x = np.where(off)
        found.append(f"page {page}: {off.sum()} pixels in {x.min()},{y.min()} {x.max()},{y.max()}")
        red = 255 - (255 - q) // 4
        red[off] = (220, 0, 0)
        bar = np.zeros((p.shape[0], 6, 3), np.uint8)
        Image.fromarray(np.hstack([p, bar, q, bar, red])).save(out / f"differ/{n}-{page}.png")
    return max(len(a), len(b)), found


def cases(out, more):
    out = pathlib.Path(out).resolve()
    tree = ROOT / "rust/migration/tree"
    listed = out / "cases.jsonl"
    for name in ("1x", "native", "differ"):
        (out / name).mkdir(parents=True, exist_ok=True)
    if not listed.exists():
        idml = out / "idml.json"
        subprocess.run(["node", tree / "idml-cases.mjs", idml, "--scripts"], check=True)
        subprocess.run(["node", tree / "picture-cases.mjs", listed, idml, *more], check=True)
    native = os.environ.get("NATIVE")
    native = [native] if native else [
        "cargo", "run", "--locked", "--release", "--manifest-path", ROOT / "rust/Cargo.toml", "-p", "postext-engine",
        "--example", "case_pages", "--features", "pdf,raster", "--"]
    runs = []
    dist = str(pathlib.Path(os.environ["POSTEXT_LETTER_DIST"]).resolve())
    for name, command in (("1x", ["node", tree / "print.mjs"]), ("native", native)):
        if any((out / name).iterdir()):
            continue
        with open(out / f"{name}.log", "w") as log:
            env = {**os.environ, "POSTEXT_ENGINE": "wasm", "POSTEXT_LETTER_DIST": dist}
            runs.append(subprocess.Popen([*command, listed, out / name], stderr=log, env=env))
    for run in runs:
        if run.wait():
            sys.exit(f"{run.args[0]} failed: read the logs in {out}")
    keys = [json.loads(line)["key"] for line in open(listed)]
    with futures.ProcessPoolExecutor(int(os.environ.get("JOBS", 6))) as pool:
        rows = list(pool.map(look, [(out, n) for n in range(len(keys))], chunksize=4))
    for n, (key, (_, found)) in enumerate(zip(keys, rows)):
        for text in found:
            print(f"{n} {key} {text}")
    print(len(rows), "cases,", sum(1 for r in rows if r[1]), "differ;", sum(r[0] for r in rows), "pages,",
          sum(len(r[1]) for r in rows), "differ")


def main():
    what, store, *rest = sys.argv[1:]
    if what == "cases":
        cases(store, rest)
        return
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
