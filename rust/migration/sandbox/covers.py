"""Verify the sheet geometry and output intent of two runs of covers.mjs.

Use the default delivery and --fogra39 on the same book selection.
PyMuPDF and Poppler are independent test tools.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess

import fitz


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def rect(box, expected, what):
    # The sheet uses mm. Allow the writer's rounding to PDF user units.
    mm = [value * 25.4 / 72 for value in (box.x0, box.y0, box.width, box.height)]
    check(all(abs(a - b) < 0.01 for a, b in zip(mm, expected)), f"{what}: {mm} != {expected}")


def inspect(report, press, counts):
    path = report.with_suffix(".pdf")
    row = json.loads(report.read_text())
    check(path.stat().st_size == row["length"] and digest(path.read_bytes()) == row["sha256"], path)
    info = subprocess.run(["pdfinfo", "-box", path], capture_output=True, check=True)
    check(re.search(rb"^Pages:\s+1\s*$", info.stdout, re.M) and not info.stderr, f"Poppler {path}: {info.stderr}")
    with fitz.open(path) as doc:
        check(len(doc) == row["pages"] == 1 and not doc.is_repaired, f"page count or repair in {path}")
        check(doc.metadata["producer"] == "postext-rust", f"producer in {path}")
        page = doc[0]
        sheet = row["sheet"]
        trim = sheet["trim"]
        check(row["page"]["cutLines"]["enabled"], f"expected printer's marks in {path}")
        # These fixtures leave 8 mm outside the bleed on each side for marks.
        rect(page.mediabox, [0, 0, sheet["width"] + 16, sheet["height"] + 16], f"{path} media")
        rect(page.bleedbox, [8, 8, sheet["width"], sheet["height"]], f"{path} bleed")
        rect(page.trimbox, [8 + trim["x"], 8 + trim["y"], trim["width"], trim["height"]], f"{path} trim")
        intent = doc.xref_get_key(doc.pdf_catalog(), "OutputIntents")
        if press:
            check(row["standard"] == "pdfx4", f"expected PDF/X-4 job {path}")
            ref = re.fullmatch(r"\[(\d+) 0 R\]", intent[1])
            check(ref, f"expected one output intent in {path}")
            xref = int(ref[1])
            check(doc.xref_get_key(xref, "S") == ("name", "/GTS_PDFX"), f"press intent in {path}")
            check(doc.xref_get_key(xref, "OutputConditionIdentifier") == ("string", "FOGRA39"), path)
            check(doc.xref_get_key(xref, "DestOutputProfile/N") == ("int", "4"), path)
            stream = int(doc.xref_get_key(xref, "DestOutputProfile")[1].split()[0])
            check(digest(doc.xref_stream(stream)) == row["outputProfile"], f"ICC bytes in {path}")
            meta = int(doc.xref_get_key(-1, "Info")[1].split()[0])
            check(doc.xref_get_key(meta, "GTS_PDFXVersion") == ("string", "PDF/X-4"), path)
        elif not row["outputProfile"]:
            check(intent[0] == "null", f"unexpected output intent in {path}")
        images = []
        for image in page.get_images():
            space = image[5]
            if press:
                check(space in ("DeviceCMYK", "DeviceGray"), f"{path} image in {space}")
            counts[space] += 1
            images.append(image[2:4])
        # Include every painted character, its location and rotation.
        text = [(run["dir"], char[0], char[2]) for run in page.get_texttrace() for char in run["chars"]]
        # #2840. Both writers used to print the same overlaid title on
        # these plain endpapers, so agreement alone missed the defect.
        if row["name"].split(".")[0] in {"pepper-carrot", "alf-layla"}:
            if row["kind"] in {"endpaperFront", "endpaperBack"}:
                check(not text and not images, f"Unexpected ink from a cover panel in {path}")
                counts["plainEndpapers"] += 1
            if row["kind"] == "cover":
                check(text, f"Missing cover text in {path}")
                counts["letteredCovers"] += 1
        counts["files"] += 1
        return row["version"], row["kind"], sheet, images, text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("normal", type=Path)
    parser.add_argument("press", type=Path)
    args = parser.parse_args()
    reports = sorted(p.name for p in args.normal.glob("*.json"))
    check(reports and reports == sorted(p.name for p in args.press.glob("*.json")), "different or empty sheet sets")
    counts = Counter()
    for name in reports:
        normal = inspect(args.normal / name, False, counts)
        press = inspect(args.press / name, True, counts)
        check(normal == press, f"the sheet, image dimensions or text geometry changed in {name}")
        counts[normal[1]] += 1
    print(json.dumps(counts))


if __name__ == "__main__":
    main()
