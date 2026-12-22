"""Compare OpenType requests, line widths, subset outlines and page pixels."""
from collections import Counter
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path

from fontTools.ttLib import TTFont
import numpy as np
import pymupdf as pdf

HOSTS = ("wasm", "native", "rust")
DIFFERENCES = {
    "language": "implicit ja english front selected normal keep passage passage-keep latin digits mixed bold bold-keep",
    "passage": "implicit ja english front selected normal keep latin digits mixed bold bold-keep",
    "keep": "implicit legacy explicit-host front selected passage latin digits mixed bold",
    "probe": "implicit front ko-region selected normal keep mixed bold bold-keep",
    "width": "implicit front ko-region selected normal keep ko-normal passage latin mixed bold bold-keep bold-ko-normal",
    "period": "implicit front ko-region selected normal keep latin digits-ko mixed bold bold-keep",
    "pixels": "implicit front ko-region selected normal keep latin digits digits-ko mixed bold bold-keep",
}


def rows(path):
    return [json.loads(v) for v in Path(path).read_text(encoding="utf-8").splitlines()]


def key(tag):
    return tag.strip().lower().replace("_", "-")


def projects(prefix, original):
    streams = [rows(str(prefix if host == "rust" else original) + "-" + host) for host in HOSTS]
    assert streams[0] == streams[1]
    result = Counter()
    files, failed = set(), []
    for a, b in zip(streams[0], streams[2], strict=True):
        assert all(a[k] == b[k] for k in ("file", "request", "locale", "chapters", "keep"))
        files.add(a["file"])
        result["editions"] += 1
        result["chapters"] += a["chapters"]
        issues = [k for k in ("tag", "language") if key(a[k]) != key(b[k])]
        if issues:
            failed.append(dict(original=a, rust=b, differences=issues))
            result.update(issues)
            if "language" in issues:
                result["affectedChapters"] += a["chapters"]
    assert files and result["chapters"]
    return dict(counts=result, files=len(files), failures=failed)


def outline(font, gid):
    # Subset IDs differ. Compare exact simple and expanded composite
    # TrueType outlines, including contour ends and on-curve points.
    table = font["glyf"]
    coords, ends, flags = table[font.getGlyphName(gid)].getCoordinates(table)
    return list(coords), list(ends), [int(f) & 1 for f in flags]


def read(path, content):
    with pdf.open(path) as doc:
        catalog = doc.pdf_catalog()
        tag = doc.xref_get_key(catalog, "Lang")[1]
        assert tag and doc.xref_get_key(catalog, "StructTreeRoot")[0] != "null"
        assert len(doc) == 1
        page = doc[0]
        assert page.get_text() == content + "\n"
        (first,) = page.get_fonts()
        face = TTFont(io.BytesIO(doc.extract_font(first[0])[-1]))
        text, origins, shapes, period = [], [], [], []
        for run in page.get_texttrace():
            for cp, gid, xy, _ in run["chars"]:
                assert gid != 0
                text.append(chr(cp))
                if gid < 0:  # continuation of a Unicode ligature
                    continue
                origins.append(list(xy))
                shapes.append(outline(face, gid))
                if cp == 46:
                    period.append(face["hmtx"][face.getGlyphName(gid)][0])
        assert "".join(text) == content and len(period) == 1
        pixels = [np.frombuffer(page.get_pixmap(dpi=dpi).samples, np.uint8) for dpi in (72, 144, 288)]
        return dict(tag=tag, origins=origins, period=period[0],
                    pages=[sha256(p).hexdigest() for p in pixels]), shapes, pixels


def project(row):
    return {k: row[k] for k in ("language", "passage", "keep", "probe", "period", "width")}


def compare(args):
    dirs = {host: Path(str(args.prefix) + "-" + host) for host in HOSTS}
    data = {h: rows(str(path) + ".jsonl") for h, path in dirs.items()}
    w, a, r = (data[h] for h in HOSTS)
    assert len(w) == len(a) == len(r) == 32
    changes = {key: [] for key in DIFFERENCES}
    report = dict(pymupdf=pdf.VersionBind, fonts=w[0]["hashes"], cases={})
    for left, addon, right in zip(w, a, r, strict=True):
        n = left["name"]
        assert n not in report["cases"] and n == addon["name"] == right["name"]
        assert left["hashes"] == report["fonts"] and left["edition"] == right["edition"]
        assert dict(left, ms=[]) == dict(addon, ms=[])
        assert not right["warnings"], (n, right["warnings"])
        files = [dirs[h] / (n + ".pdf") for h in HOSTS]
        assert files[0].read_bytes() == files[1].read_bytes()
        first, lshape, lp = read(files[0], left["content"])
        second, rshape, rp = read(files[2], left["content"])
        assert first["tag"] == second["tag"], n
        assert len(lshape) == len(rshape) == len(right["paint"])
        origin = np.max(np.abs(np.array(first["origins"]) - np.array(second["origins"])))
        painted = np.max(np.abs(np.array(second["origins"]) - np.array(right["paint"])[:, 1:3]))
        expected_shift = 0.008 if args.capture_before and n == "mixed" else 0
        assert abs(origin - expected_shift) < 0.0001 and painted < 0.0001, (n, origin, painted)
        channels = []
        for u, v in zip(lp, rp, strict=True):
            diff = np.abs(u.astype(np.int16) - v)
            channels.append([int(np.count_nonzero(diff)), int(diff.max())])
        outlines = [k for k, (x, y) in enumerate(zip(lshape, rshape, strict=True)) if x != y]
        assert bool(outlines) == any(c[0] > 0 for c in channels), (n, outlines, channels)
        for k in ("language", "passage"):
            if key(left[k]) != key(right[k]):
                changes[k].append(n)
        for k in ("keep", "probe"):
            if left[k] != right[k]:
                changes[k].append(n)
        if abs(left["width"] - right["width"]) > 0.00001:
            changes["width"].append(n)
        if first["period"] != second["period"]:
            changes["period"].append(n)
        if outlines:
            changes["pixels"].append(n)
        assert left["period"] == right["period"], n
        report["cases"][n] = dict(
            text=left["content"], edition=left["edition"], weight=left["weight"],
            original=dict(**project(left), pdf=first, segments=left["segments"], trace=left["trace"]),
            rust=dict(**project(right), pdf=second, paint=right["paint"], locale=right["locale"]),
            maxOriginDeltaPt=float(origin), differentOutlines=outlines, differentChannels=channels,
        )
        if left["measure"]:
            report["compose"] = dict(wasm=left["ms"], native=addon["ms"], rust=right["ms"],
                                     requests=right["requests"], allocBytes=right["allocBytes"])
    report["differences"] = changes
    report["projects"] = projects(args.projects, args.original or args.projects)
    expected = DIFFERENCES if args.capture_before else {}
    for k, found in changes.items():
        assert sorted(found) == sorted(expected.get(k, "").split()), (k, found)
    if not args.capture_before:
        baseline = json.loads((Path(__file__).parent.parent / "results/config/edition-ink-before.json").read_text())
        assert report["fonts"] == baseline["fonts"]
        assert report["cases"].keys() == baseline["cases"].keys()
        for name, result in report["cases"].items():
            old = baseline["cases"][name]
            assert result["original"] == old["original"], name
            assert result["edition"] == old["edition"] and result["text"] == old["text"]
            assert result["rust"]["pdf"]["pages"] == old["original"]["pdf"]["pages"]
    counts = report["projects"]["counts"]
    assert counts["tag"] == (92 if args.capture_before else 0)
    assert counts["language"] == (91 if args.capture_before else 0)
    print("cases", len(w), "differences", {k: len(v) for k, v in changes.items()}, "projects", dict(counts))
    for k, values in report["compose"].items():
        if values:
            assert len(values) == 101
            print(k, *(round(sorted(values)[p], 6) for p in (50, 95, 99)))
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(report, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("projects", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--original", type=Path, help="prefix of unchanged project host controls")
    parser.add_argument("--capture-before", action="store_true")
    compare(parser.parse_args())
