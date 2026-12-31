"""Verify the painted result of SVG ink selection, including the actual plates.

Run from the checkout with an installed npm package and a standalone CLI.
PyMuPDF, Pillow and Ghostscript are independent test readers only.
"""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

import fitz
from PIL import Image

RED = (228, 0, 43)
BLUE = (0, 163, 224)
WHITE = (255, 255, 255)
BLACK = (0, 0, 0)
CMYK = {"Cyan", "Magenta", "Yellow", "Black"}


def project(folder, artwork):
    folder.mkdir()
    manifest = {
        "name": "Press colour chart", "id": "ink-chart", "version": 2, "configVersion": 29, "locale": "en",
        "resources": [{"id": "chart", "kind": "svg", "file": "resources/chart.svg", "typeId": "figure",
                       "width": 400, "height": 120}],
        "chapters": [{"file": "p.md", "title": "Test"}],
        "config": {"print": {"inks": [
            {"name": "Warm red", "aliases": ["Red, deep", "Dark red"], "cmyk": {"c": 5, "m": 80, "y": 50, "k": 10}},
            {"name": "To process", "output": "process"},
            {"name": "Cool blue", "cmyk": {"c": 100, "m": 55, "y": 0, "k": 0}},
        ]}},
    }
    for name in ("screen", "press"):
        if name == "press":
            manifest["config"]["print"].update(standard="pdfx4", outputProfile="fogra39", preflight={"enabled": True})
        with ZipFile(folder / f"{name}.postext", "w", ZIP_DEFLATED) as z:
            z.writestr("preset.json", json.dumps(manifest))
            z.writestr("p.md", "![Colour chart](chart.svg)\n")
            z.writestr("resources/chart.svg", f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 120">{artwork}</svg>')
            z.write("apps/web/public/icc/fogra39.icc", "press.icc")


def samples(file, screen):
    with fitz.open(file) as doc:
        assert len(doc) == 1
        page = doc[0]
        pix = page.get_pixmap()
        # Hollow rectangles have a stroke path but no interior paint.
        rects = [d["rect"] for d in page.get_drawings()
                 if d["rect"].width > 10 and abs(d["rect"].height / d["rect"].width - 2.4) < 0.001]
        assert len(rects) == 8, (file, rects)
        points = [(int((r.x0 + r.x1) / 2), int((r.y0 + r.y1) / 2)) for r in rects]
        if screen:
            assert b"/Separation" not in file.read_bytes()
            return [pix.pixel(x, y) for x, y in points]
        assert b"PDF/X-4" in file.read_bytes()
    with TemporaryDirectory() as out:
        subprocess.run(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=tiffsep", "-r144",
                        f"-sOutputFile={out}/page.tif", str(file)], check=True)
        plates = {}
        for path in Path(out).glob("page(*).tif"):
            with Image.open(path) as channel:
                plates[path.stem[5:-1]] = [255 - channel.getpixel((x * 2, y * 2)) for x, y in points]
        return plates


def check(folder, host, rgb, red, blue, process):
    pixels = samples(folder / f"{host}-screen.pdf", True)
    for actual, expected in zip(pixels, rgb, strict=True):
        assert all(abs(a - b) <= 1 for a, b in zip(actual, expected, strict=True)), (host, actual, expected)
    plates = samples(folder / f"{host}-press.pdf", False)
    assert set(plates) == CMYK | {"Warm red", "Cool blue"}, (host, plates)
    for ink, expected in [("Warm red", red), ("Cool blue", blue)]:
        for value, percent in zip(plates[ink], expected, strict=True):
            assert abs(value - percent * 2.55) <= 1, (host, ink, plates[ink], expected)
    for i in range(8):
        amount = max(plates[ink][i] for ink in CMYK)
        assert (amount > 100 if i in process else amount == 0), (host, i, plates)
    print(f"{folder.name} {host} matched all eight screen colours and all six plates")
    return pixels, plates


def run(folder, args, drawing, *expected):
    project(folder, drawing)
    for name in ("screen", "press"):
        flags = [] if name == "screen" else ["--color-space", "cmyk", "--pdfx", "x4", "--profile", "fogra39"]
        subprocess.run([args.cli, "pdf", folder / f"{name}.postext", "--offline", "--cache-dir", folder / "cache",
                        *flags, "-o", folder / f"cli-{name}.pdf"],
                       check=True)
    subprocess.run(["node", Path(__file__).with_suffix(".mjs"), args.installed, folder], check=True)
    native = check(folder, "cli", *expected)
    wasm = check(folder, "wasm", *expected)
    assert native == wasm, (native, wasm)


DIRECT = """<style>.spot { fill: #00a3e0 icc-named-color(P, 'Cool blue', 15) }</style>
<rect width="50" height="120" fill="#e4002b icc-named-color(PANTONE, &quot;Red, deep&quot;)"/>
<rect x="50" width="50" height="120" fill="#e4002b"/>
<rect x="100" width="50" height="120" fill="#00a3e0" data-spot="Cool blue" data-spot-tint="60%"/>
<rect x="150" width="50" height="120" fill="#e4002b" data-spot="Dark red" data-spot-tint=".25"/>
<rect x="200" width="50" height="120" class="spot"/>
<rect x="250" width="50" height="120" fill="#00a3e0" data-spot="To process"/>
<rect x="300" width="50" height="120" fill="#000001"/>
<rect x="350" width="50" height="120" fill="#000000"/>
<defs><rect id="unused" width="30" height="60" fill="green" data-spot="Hidden"/></defs>
"""

STYLED = """<style>.red {fill:#e4002b} .skip {fill:none; stroke:#e4002b;} .green {fill:#00a3e0 !important}</style>
<rect width="50" height="120" class="red" data-spot="Dark red"/>
<g style="fill:none;stroke:#e4002b;stroke-width:2"><rect x="50" width="50" height="120" data-spot="Dark red"/></g>
<g class="skip"><rect x="100" width="50" height="120" data-spot="Cool blue"/></g>
<rect x="150" width="50" height="120" class="green" data-spot="Cool blue"/>
<rect x="200" width="50" height="120" class="red" style="fill:#00a3e0" data-spot="Cool blue"/>
<g style="fill:#00a3e0"><rect x="250" width="50" height="120" data-spot="Cool blue"/></g>
<rect x="300" width="50" height="120" style="fill:#e4002b icc-named-color(P,'Dark red') !important"/>
<rect x="350" width="50" height="120" fill="#000000"/>"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--installed", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as out:
        run(Path(out) / "direct", args, DIRECT,
            [RED, RED, BLUE, RED, BLUE, BLUE, (0, 0, 1), BLACK],
            [100, 0, 0, 25, 0, 0, 0, 0], [0, 0, 60, 0, 15, 0, 0, 0], {1, 5, 6, 7})
        run(Path(out) / "styled", args, STYLED,
            [RED, WHITE, WHITE, BLUE, BLUE, BLUE, RED, BLACK],
            [100, 0, 0, 0, 0, 0, 100, 0], [0, 0, 0, 100, 100, 100, 0, 0], {7})


if __name__ == "__main__":
    main()
