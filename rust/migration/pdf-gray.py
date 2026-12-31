#!/usr/bin/env python3
"""Check black separation, titles and empty PDF/A-4f jobs from the packaged CLI (#2762).

Run with the CLI path as the only argument. Needs Pillow, PyMuPDF,
Ghostscript (gs) and veraPDF. No test assets or user settings are changed.
"""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from xml.etree import ElementTree

import fitz
from PIL import Image


# Value of a neutral 128 sample in DeviceGray. Default press profile, FOGRA39.
MIDDLE = {None: 128, "none": 128, "profile": 115, 0: 50, 15: 84, 25: 113, 30: 127, 40: 149, 50: 166}


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def run(*args):
    result = subprocess.run(args, capture_output=True, text=True)
    require(result.returncode == 0, (args, result.stderr, result.stdout))
    return result.stdout


def project(root, cli, text, settings, picture=None, archive=False, second=False):
    first = {"title": "First chapter", "file": "first.md"}
    chapters = [first]
    (root / first["file"]).write_text(text, encoding="utf-8")
    if second:
        chapters.append({"file": "second.md", "title": "Second chapter"})
        (root / "second.md").write_text("# Second chapter\n\nMore text.", encoding="utf-8")
    book = dict(id="press", name="My book", locale="en", version=2, configVersion=29,
                chapters=chapters, config=settings, resources=[picture] if picture else [])
    (root / "preset.json").write_text(json.dumps(book), encoding="utf-8")
    path = root / ("archive.pdf" if archive else "book.pdf")
    args = ["--pdfa", "4f", "--validate"] if archive else []
    run(cli, "pdf", root, "-o", path, *args)
    return path


def plates(path, rect):
    out = path.with_name("page.tif")
    run("gs", "-q", "-dBATCH", "-dNOPAUSE", "-dSAFER", "-dFirstPage=1", "-dLastPage=1",
        "-sDEVICE=tiffsep", "-r144", "-o", out, path)
    for plate in ["Cyan", "Magenta", "Yellow", "Black"]:
        with Image.open(out.with_name(f"page({plate}).tif")) as image:
            inks = [255 - image.getpixel((round((rect.x0 + rect.width * f) * 2), round(rect.y0 + rect.y1)))
                    for f in (1/6, 1/2, 5/6)]
        if plate == "Black":
            require(inks[0] == 255 and 0 < inks[1] < 255 and inks[2] == 0, (path, plate, inks))
        else:
            require(inks == [0, 0, 0], (path, plate, inks))


def picture(root, cli, mode, kind, gain):
    file = f"picture.{kind}"
    row = bytes([0] * 32 + [128] * 32 + [255] * 32)
    image = Image.frombytes("L", (96, 32), row * 32).convert(mode)
    if mode == "LA":
        image.putalpha(192)
    image.save(root / file, quality=100, subsampling=0)
    resource = dict(id="sample", kind="bitmap", typeId="figure", file=file, width=96, height=32)
    if kind == "tif":
        resource["printFile"] = file
        resource["file"] = "thumbnail.png"
        Image.new("RGB", image.size, "red").save(root / resource["file"])
    setting = {} if gain is None else {"grayDotGain": gain}
    config = {"print": {"standard": "pdfx4", "imageColor": setting}}
    path = project(root, cli, f'# First chapter\n\n![Sample]({resource["file"]})', config, resource)
    with fitz.open(path) as doc:
        page = doc[0]
        images = [i for i in page.get_images(full=True) if i[2:4] == image.size]
        require(len(images) == 1, (root, images))
        ref, mask, _, _, depth, space, *_ = images[0]
        pixels = fitz.Pixmap(doc, ref)
        samples = [pixels.pixel(x, 15) for x in (13, 44, 77)]
        if mode == "RGB":
            require(space == "DeviceCMYK" and any(samples[0][:3]), (root, space, samples))
            return
        require(depth == 8 and space == "DeviceGray", (root, depth, space))
        require(samples == [(0,), (MIDDLE[gain],), (255,)], (root, samples))
        require(bool(mask) == (mode == "LA"), (root, mask))
        if mask:
            require(fitz.Pixmap(doc, mask).pixel(44, 15) == (192,), (root, "alpha"))
        else:
            plates(path, page.get_image_rects(ref)[0])


def titles(root, cli, front, second):
    title = "Manual Title" if front else "My book"
    prefix = "---\ntitle: Manual Title\n---\n\n" if front else ""
    for archive in (False, True):
        path = project(root, cli, prefix + "# First chapter\n\nText.", {}, archive=archive, second=second)
        with fitz.open(path) as doc:
            if not archive:
                require(doc.metadata["title"] == title, (root, doc.metadata["title"]))
                continue
            xmp = ElementTree.fromstring(doc.get_xml_metadata())
            require(xmp.findtext(".//{http://purl.org/dc/elements/1.1/}title//"
                                 "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}li") == title, root)
            require(doc.embfile_count() == 0, (root, "unexpected file attachment"))
        verdict = run("verapdf", "--format", "text", "-f", "4f", path)
        require(any(line.startswith("PASS ") for line in verdict.splitlines()), verdict)


def main(cli):
    for mode, kind in [("L", "png"), ("LA", "png"), ("L", "jpg"), ("L", "tif"), ("RGB", "png")]:
        for gain in (MIDDLE if mode != "RGB" else [None, "none", 30]):
            with tempfile.TemporaryDirectory(prefix=f"postext-{mode}-{kind}-{gain}-") as folder:
                picture(Path(folder), cli, mode, kind, gain)
    for front, second in [(False, False), (False, True), (True, False)]:
        with tempfile.TemporaryDirectory(prefix="postext-title-") as folder:
            titles(Path(folder), cli, front, second)
    print("39 images, 27 sets of plates, 3 ordinary PDFs and 3 PDF/A-4f files passed")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
