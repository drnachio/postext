"""Verify the display list, actual PDF letter positions, reading and pixels."""
import argparse
import hashlib
import io
import json
from pathlib import Path

import fontTools
from fontTools.ttLib import TTFont
import numpy as np
import pymupdf as pdf

HOSTS = ("wasm", "native", "rust")
WIDER = {"legacy": 2, "host": 2, "edition": 2, "several-host": 5,
         "mixed-host": 2, "nbsp-host": 2, "latin-document": 2}
LANGUAGE = {"legacy", "edition", "current"}


def load(path):
    data = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    result = {v["name"]: v for v in data}
    assert len(result) == len(data) == 27
    return result


def same(a, b):
    return max(abs(x - y) for u, v in zip(a, b, strict=True) for x, y in zip(u, v, strict=True))


def inspect(path, v):
    assert path.stat().st_size == v["bytes"]
    with pdf.open(path) as doc:
        assert len(doc) == 1
        lang = doc.xref_get_key(doc.pdf_catalog(), "Lang")[1]
        page = doc[0]
        reading = "".join(s["text"] for b in page.get_text("dict")["blocks"]
                          for line in b["lines"] for s in line["spans"] if s["bbox"][1] < 50)
        xref = next(f[0] for f in page.get_fonts() if "NotoSansKR-Bold" in f[3])
        font = TTFont(io.BytesIO(doc.extract_font(xref)[-1]))
        assert font["head"].unitsPerEm == 1000
        # A ligature can have several code points, but just one origin and outline.
        positions, advances, shapes = [], [], []
        trace = ""
        for run in page.get_texttrace():
            if run["bbox"][1] >= 50:
                continue
            assert "NotoSansKR-Bold" in run["font"] and abs(run["size"] - 8) < .0001
            for cp, gid, xy, _ in run["chars"]:
                trace += chr(cp)
                if gid < 0:
                    continue
                assert gid > 0
                glyph = font.getGlyphName(gid)
                positions.append(list(xy))
                advances.append(font["hmtx"][glyph][0])
                points, ends, flags = font["glyf"][glyph].getCoordinates(font["glyf"])
                shapes.append([list(points), list(ends), list(flags)])
        digest = hashlib.sha256(json.dumps(shapes).encode("ascii")).hexdigest()
        crops = []
        for ratio in (1, 2, 4):
            pix = page.get_pixmap(matrix=pdf.Matrix(ratio, ratio), clip=pdf.Rect(30, 26, 135, 47))
            crops.append(np.frombuffer(pix.samples, dtype=np.uint8).astype(np.int16))
        return dict(xy=positions, hmtx=advances, outline=digest, reading=reading, trace=trace, lang=lang), crops


def summarize(row):
    if not row.get("ms"):
        return {}
    samples = sorted(row["ms"])
    assert len(samples) == 101 and samples[0] > 0
    print(row["name"], *(round(samples[i], 6) for i in [50, 95, 99]), "ms", row["bytes"], "bytes")
    return {k: row[k] for k in ("ms", "requests", "allocBytes") if k in row}


def verify(args):
    dirs = {h: Path(str(args.prefix) + "-" + h) for h in HOSTS}
    inputs = {h: load(Path(str(d) + ".jsonl")) for h, d in dirs.items()}
    w, a, r = (inputs[h] for h in HOSTS)
    assert w.keys() == a.keys() == r.keys()
    report = dict(pymupdf=pdf.VersionBind, fontTools=fontTools.__version__, fonts=w["legacy"]["hashes"], cases={})
    totals = [0, 0, 0]
    for name in w:
        ref, rust = w[name], r[name]
        assert ref["hashes"] == report["fonts"]
        assert {k: v for k, v in ref.items() if k != "ms"} == {k: v for k, v in a[name].items() if k != "ms"}
        assert not rust["warnings"] and rust["text"] == ref["text"]
        for key in ("x", "y", "width"):
            assert abs(ref[key] - rust[key]) < 1e-6, (name, key)
        assert abs(sum(g[3] for g in rust["glyphs"]) - rust["width"]) < 1e-6
        expected_lang = ref["manifest"]["config"].get("locale", ref["manifest"]["locale"])
        signals, rgb = {}, {}
        data = {}
        for host, root in dirs.items():
            row = inputs[host][name]
            signals[host], rgb[host] = inspect(root / (name + ".pdf"), row)
            signal = signals[host]
            label = "en-US" if args.legacy_metadata and host != "rust" and name in LANGUAGE else expected_lang
            assert signal["lang"] == label, (name, host, signal["lang"], label)
            old_reading = args.capture_before and host != "rust"
            visible = ref["text"].replace("\u00a0", " ") if old_reading else ref["text"]
            assert signal["reading"] == visible, (name, host, signal["reading"], visible)
            assert signal["trace"] in (ref["text"], ref["text"].replace("\u00a0", " "))
            if row.get("ms"):
                print(host, end=" ")
            data[host] = dict(bytes=row["bytes"], **summarize(row))
        assert signals["wasm"] == signals["native"]
        assert all(np.array_equal(x, y) for x, y in zip(rgb["wasm"], rgb["native"], strict=True))
        before, direct = signals["wasm"], signals["rust"]
        assert direct["outline"] == before["outline"]
        assert same(direct["xy"], [g[1:3] for g in rust["glyphs"]]) < .0001
        n = WIDER.get(name, 0) if args.capture_before else 0
        distances = [b - d for b, d in zip(before["hmtx"], direct["hmtx"], strict=True)]
        assert [x for x in distances if x] == [53] * n, (name, distances)
        gap = same(before["xy"], direct["xy"])
        assert abs(gap - .424 * n) < .0001, (name, gap, n)
        delta = [np.abs(x - y) for x, y in zip(rgb["wasm"], rgb["rust"], strict=True)]
        differences = [[int(np.count_nonzero(d)), int(d.max())] for d in delta]
        assert all(bool(k) == bool(n) for k, _ in differences), (name, differences)
        totals = [a + int(k > 0) for a, (k, _) in zip(totals, differences, strict=True)]
        report["cases"][name] = dict(line={k: ref[k] for k in ("text", "x", "y", "width", "mode", "runs")},
                                     glyphs=rust["glyphs"], original=before, rust=direct,
                                     maxDeltaPt=gap, channelDifferences=differences, costs=data)
    print("different raster strips at 72, 144, 288 dpi", totals)
    if not args.capture_before:
        baseline = json.loads((Path(__file__).parent.parent / "results/config/spaces-before.json").read_text())
        assert baseline["fonts"] == report["fonts"]
        for name, result in report["cases"].items():
            old = baseline["cases"][name]
            for k in ("line", "glyphs", "rust"):
                assert result[k] == old[k], (name, k)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--capture-before", action="store_true", help="require the seven original placement differences")
    parser.add_argument("--legacy-metadata", action="store_true", help="require the three implicit English tags")
    result = parser.parse_args()
    evidence = verify(result)
    with result.out.open("x", encoding="utf-8") as file:
        json.dump(evidence, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")
