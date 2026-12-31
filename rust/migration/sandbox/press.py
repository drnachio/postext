"""Check a change to the lossless encoding of the Sandbox PDF/X-4 images.

Use two print.mjs --fogra39 runs on the same book. PyMuPDF and the Poppler
pdftoppm command are independent test dependencies. Neither ships in the SDK.
"""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess

import fitz


def check(ok, what):
    if not ok:
        raise ValueError(what)


def poppler(path):
    digest = hashlib.sha256()
    with subprocess.Popen(["pdftoppm", "-r", "72", path], stdout=subprocess.PIPE) as process:
        for chunk in iter(lambda: process.stdout.read(1024 * 1024), b""):
            digest.update(chunk)
    check(process.returncode == 0, f"pdftoppm could not read {path}")
    check(digest.digest() != hashlib.sha256(b"").digest(), "empty Poppler output")
    return digest.hexdigest()


def image_dictionary(s):
    return re.sub(r"\s*/(Length \d+|DecodeParms <<[^>]+>>)", "", s)


def compare(a, b, profile):
    check(len(a) == len(b) > 0, "page count")
    check(a.xref_length() == b.xref_length(), "object count")
    # Change only the compression of CMYK samples. Masks, fonts, page
    # commands, navigation, profiles and metadata must remain intact.
    images = set()
    filtered = 0
    decoded = 0
    intents = 0
    for i in range(1, a.xref_length()):
        left, right = a.xref_object(i), b.xref_object(i)
        if "/Subtype /Image" in left and "/ColorSpace /DeviceCMYK" in left:
            images.add(i)
            check(image_dictionary(left) == image_dictionary(right), f"image dictionary {i}")
            old = a.xref_stream(i)
            check(old and old == b.xref_stream(i), f"image samples {i}")
            decoded += len(old)
            filtered += "/Predictor 15" in right
        else:
            check(left == right, f"object {i}")
            if a.xref_is_stream(i):
                check(a.xref_stream_raw(i) == b.xref_stream_raw(i), f"stream {i}")
        intent = re.search(r"/DestOutputProfile (\d+) 0 R", right)
        if intent:
            check(b.xref_stream(int(intent[1])) == profile, "output profile")
            intents += 1
    check(intents == 1, "expected the specified output intent")
    check(filtered > 0, "no separated photo used prediction")
    for n, (left, right) in enumerate(zip(a, b, strict=True), 1):
        check(left.rect == right.rect, f"page size {n}")
        check(left.get_pixmap().samples == right.get_pixmap().samples, f"MuPDF rendering {n}")
    return len(images), filtered, decoded


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--profile", type=Path, default=Path("apps/web/public/icc/fogra39.icc"))
    args = parser.parse_args()
    with fitz.open(args.reference) as a, fitz.open(args.candidate) as b:
        images, filtered, decoded = compare(a, b, args.profile.read_bytes())
        pages = len(a)
    check(poppler(args.reference) == poppler(args.candidate), "Poppler rendering")
    print(f"{pages} pages, {images} CMYK images, {filtered} predicted, {decoded} identical sample bytes")
