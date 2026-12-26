#!/usr/bin/env python3
"""Compare the vector plates of a PDF with librsvg, an independent renderer.

  pdf-plates.py OUT COMMAND...

COMMAND is the start of a command line: `postext-native`, or `bun
packages/postext-cli/src/main.ts`. Each plate of `pdf-vector.mjs` is set as
a figure of a small book, printed with `COMMAND pdf` and drawn at 288 dpi.
A pixel differs when it is outside the range of the 3 by 3 pixels around it
in the drawing of librsvg, by more than 12 of 256 in a channel. The check
fails when a plate has more than 1 % of such pixels. The plate with a word
is only printed: librsvg takes the face from the machine.
Needs numpy, Pillow, node, `pdftoppm` and `rsvg-convert`.
"""
import concurrent.futures as futures
import json
import pathlib
import re
import subprocess
import sys

import numpy as np
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
FLOOR = [0xD4, 0xED, 0xF1]
VERSION = re.search(r"CONFIG_VERSION: u64 = (\d+)", (ROOT / "rust/crates/engine/src/project/mod.rs").read_text())


def pixels(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(int)


def print_plate(out, command, name, svg):
    book = out / name / "book"
    (book / "resources").mkdir(parents=True)
    (book / "resources/map.svg").write_text(svg)
    (book / "p.md").write_text("![Plate](map.svg)\n")
    picture = {"id": "map", "kind": "svg", "file": "resources/map.svg", "typeId": "figure", "width": 200, "height": 100}
    (book / "preset.json").write_text(json.dumps({
        "version": 2, "id": "art", "name": "Art", "locale": "en", "configVersion": int(VERSION[1]), "config": {},
        "chapters": [{"file": "p.md", "title": "Art"}], "resources": [picture]}))
    pdf = out / name / "book.pdf"
    subprocess.run([*command, "pdf", str(book), "--offline", "-o", str(pdf)], check=True, capture_output=True, cwd=ROOT)
    subprocess.run(["pdftoppm", "-r", "288", "-singlefile", str(pdf), str(out / name / "page")], check=True)
    return pixels(out / name / "page.ppm")


def main():
    out, command = pathlib.Path(sys.argv[1]), sys.argv[2:]
    module = (ROOT / "rust/migration/pdf-vector.mjs").as_uri()
    code = f"import {{vectors}} from {json.dumps(module)}; console.log(JSON.stringify(vectors.map(v => v[2])))"
    plates = json.loads(subprocess.check_output(["node", "--input-type=module", "-e", code]))
    with futures.ThreadPoolExecutor(5) as pool:
        pages = list(pool.map(lambda p: print_plate(out, command, p["name"], p["svg"]), plates))
    # The first plate has an opaque ground, which tells the place of all.
    rows, columns = np.where(abs(pages[0] - FLOOR).max(2) < 3)
    top, left, bottom, right = rows.min(), columns.min(), rows.max() + 1, columns.max() + 1
    height, width = bottom - top, right - left
    failed = 0
    for plate, page in zip(plates, pages):
        folder = out / plate["name"]
        subprocess.run(["rsvg-convert", "-w", str(width), "-h", str(height), "--background-color", "white", "-o",
                        str(folder / "drawing.png"), str(folder / "book/resources/map.svg")], check=True)
        drawing = pixels(folder / "drawing.png")[:height, :width]
        page = page[top:bottom, left:right][:drawing.shape[0], :drawing.shape[1]]
        padded = np.pad(drawing, ((1, 1), (1, 1), (0, 0)), "edge")
        h, w = drawing.shape[:2]
        near = np.stack([padded[y:y + h, x:x + w] for y in range(3) for x in range(3)])
        off = np.maximum(near.min(0) - page, page - near.max(0)).max(2)
        share = 100 * (off > 12).mean()
        wrong = share > 1 and plate["name"] != "text"
        failed += wrong
        print(f"{plate['name']:16} {share:6.2f} %  most {off.max():3} {'DIFFERS' if wrong else ''}".rstrip())
    return 1 if failed else 0


sys.exit(main())
