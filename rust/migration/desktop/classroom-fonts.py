"""Check the fonts in Adobe's classroom PDF proofs against the supplied static faces."""
import argparse
from collections import defaultdict
from functools import lru_cache
from io import BytesIO
from pathlib import Path

import fitz
from fontTools.cffLib import CFFFontSet
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont


@lru_cache(maxsize=32)
def outlines(data):
    # Subset names, glyph numbers, hinting and the font container may
    # differ. Compare the actual paths, including composite components.
    if data[:4] in (b"OTTO", b"\0\1\0\0"):
        face = TTFont(BytesIO(data)).getGlyphSet()
    else:
        cff = CFFFontSet()
        cff.decompile(BytesIO(data), None)
        face = cff[cff.fontNames[0]].CharStrings
    paths = set()
    for name in face.keys():
        if name == ".notdef":
            continue
        pen = DecomposingRecordingPen(face)
        face[name].draw(pen)
        if pen.value:
            paths.add(tuple(pen.value))
    return paths


def verify(folder, serif, pattern):
    expected = {
        "SourceSerif4-Regular": serif, "SourceSerif4-Bold": serif,
        "SourceSans3-Regular": "ttf", "SourceSans3-SemiBold": "ttf", "SourceSans3-Bold": "ttf",
    }
    fonts = folder / "input" / "Document fonts"
    supplied = {name: outlines((fonts / f"{name}.{kind}").read_bytes()) for name, kind in expected.items()}
    proofs = sorted((folder / "roundtrip").glob(pattern))
    if not proofs:
        raise ValueError(f"No proofs matching {pattern} in {folder}")
    subsets = 0
    paths = defaultdict(set)
    for proof in proofs:
        with fitz.open(proof) as pdf:
            refs = {entry[0] for page in pdf for entry in page.get_fonts(full=True)}
            used = set()
            for ref in sorted(refs):
                full_name, kind, _, data = pdf.extract_font(ref)
                name = full_name.split("+")[-1]
                if name not in supplied or not data:
                    raise ValueError(f"{proof} — unexpected or unembedded font {name}")
                if kind != ("cff" if expected[name] == "otf" else "ttf"):
                    raise ValueError(f"{proof} — unexpected format {kind} for {name}")
                subset = outlines(data)
                if not subset or not subset.issubset(supplied[name]):
                    raise ValueError(f"{proof} — outlines differ for {name} in object {ref}")
                paths[name].update(subset)
                used.add(name)
                subsets += 1
            if used != expected.keys():
                raise ValueError(f"{proof} — missing {sorted(expected.keys() - used)}")
    print(f"{folder.name} — {len(proofs)} PDFs, {subsets} embedded subsets")
    for name in sorted(paths):
        print(f"  {name} {expected[name]} — {len(paths[name])} distinct outlines match")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="directory with input and roundtrip")
    parser.add_argument("--serif", choices=("ttf", "otf"), required=True)
    parser.add_argument("--pattern", default="*.pdf", help="select only classroom proofs")
    args = parser.parse_args()
    verify(args.folder, args.serif, args.pattern)
