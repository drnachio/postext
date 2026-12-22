"""Verify /Lang, Dublin Core language, structure and the actual page contents."""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import xml.etree.ElementTree as ET

from fontTools.ttLib import TTFont
import numpy as np
import pymupdf as pdf

HOSTS = ("wasm", "native", "rust")
PERIOD = {"current", "front", "different-request", "map-fallback"}
OLD = {"hyphenation": "de", "precedence": "ja", "explicit": "es-MX"}


def records(root):
    inputs = [json.loads(v) for v in Path(str(root) + ".jsonl").read_text(encoding="utf-8").splitlines()]
    result = {v["name"]: v for v in inputs}
    assert len(result) == len(inputs) == 24
    return result


def inspect(path, row):
    with pdf.open(path) as doc:
        assert len(doc) == 1 and path.stat().st_size == row["bytes"]
        catalog = doc.pdf_catalog()
        tag = doc.xref_get_key(catalog, "Lang")[1]
        tagged = doc.xref_get_key(catalog, "StructTreeRoot")[0] != "null"
        assert tagged == row["accessible"]
        xmp = doc.get_xml_metadata()
        langs = []
        if xmp:
            xml = ET.fromstring(xmp)
            langs = [n.text for n in xml.findall(".//{http://purl.org/dc/elements/1.1/}language//"
                                                 "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}li")]
        assert langs == ([tag] if tagged else []), (path, langs)
        overrides = [doc.xref_get_key(k, "Lang")[1] for k in range(1, doc.xref_length())
                     if k != catalog and doc.xref_get_key(k, "Lang")[0] == "string"]
        page = doc[0]
        text = page.get_text()
        assert text == "한지.\n첫 번째 장\n"
        xref = next(f[0] for f in page.get_fonts() if "NotoSansKR-Regular" in f[3])
        font = TTFont(io.BytesIO(doc.extract_font(xref)[-1]))
        trace = sorted(page.get_texttrace(), key=lambda s: (s["bbox"][1], s["bbox"][0]))
        glyphs = []
        for s in trace:
            for cp, gid, xy, _ in s["chars"]:
                assert gid > 0
                glyphs.append((cp, list(xy), gid))
        assert "".join(chr(g[0]) for g in glyphs) == "첫 번째 장한지."
        period = font["hmtx"][font.getGlyphName(glyphs[-1][2])][0]
        raster = page.get_pixmap()
        return dict(tag=tag, xmp=langs, tagged=tagged, overrides=overrides, period=period, origins=[g[1] for g in glyphs],
                    text=text, paint=sha256(raster.samples).hexdigest(),
                    operators=sha256(page.read_contents()).hexdigest()), np.frombuffer(raster.samples, np.uint8)


def original_operators(path):
    # The break after the first Hangul syllable splits one display run.
    # Prove that reversing exactly that split restores the entire old stream.
    split = (b"54.51968504 66.29291339 Tm <0001> Tj\nET\nQ\nq\n0 0 0 rg\n"
             b"BT /F0 8 Tf\n1 0 0 -1 61.87968504 66.29291339 Tm [<00020003>] TJ")
    joined = b"54.51968504 66.29291339 Tm [<000100020003>] TJ"
    with pdf.open(path) as doc:
        stream = doc[0].read_contents()
    assert stream.count(split) == 1
    return sha256(stream.replace(split, joined)).hexdigest()


def compare(args):
    dirs = {h: Path(str(args.prefix) + "-" + h) for h in HOSTS}
    inputs = {h: records(path) for h, path in dirs.items()}
    w, a, r = (inputs[h] for h in HOSTS)
    assert w.keys() == a.keys() == r.keys()
    report = dict(pymupdf=pdf.VersionBind, fonts=w["current-tagged"]["hashes"], cases={})
    wrong = different = 0
    for name in w:
        ref, rust = w[name], r[name]
        key = name.rsplit("-", 1)[0]
        assert ref["hashes"] == report["fonts"]
        assert {k: v for k, v in ref.items() if k != "ms"} == {k: v for k, v in a[name].items() if k != "ms"}
        assert ref["edition"] == rust["edition"] and not rust["warnings"]
        assert abs(rust["width"] - ref["width"]) < 1e-6
        data, images, costs = {}, {}, {}
        for host, root in dirs.items():
            row = inputs[host][name]
            data[host], images[host] = inspect(root / (name + ".pdf"), ref | {"bytes": row["bytes"]})
            local = []
            if args.capture_before and host == "rust" and ref["accessible"]:
                original = {"explicit": "es_mx", "traditional": "zh_hant_tw", "front": "ko", "hyphenation": "de"}
                if key in original:
                    local = [original[key]]
            assert data[host]["overrides"] == local, (name, host, data[host]["overrides"])
            expected = ref["expected"]
            if args.capture_before and host != "rust":
                expected = OLD.get(key, "en-US")
            assert data[host]["tag"] == expected, (name, host, data[host]["tag"], expected)
            costs[host] = {k: row[k] for k in ("bytes", "ms", "requests", "allocBytes") if row.get(k)}
            if row.get("ms"):
                samples = sorted(row["ms"])
                assert len(samples) == 101 and min(samples) > 0
                print(host, [round(samples[i], 6) for i in [50, 95, 99]], "ms", row["bytes"], "bytes")
        old, direct = data["wasm"], data["rust"]
        assert old == data["native"]
        wrong += old["tag"] != direct["tag"]
        diff = max(abs(x - y) for p, q in zip(old["origins"], direct["origins"], strict=True)
                   for x, y in zip(p, q, strict=True))
        assert diff < .0001
        pixels = np.abs(images["wasm"].astype(np.int16) - images["rust"])
        delta = [int(np.count_nonzero(pixels)), int(pixels.max())]
        known = args.period_control and key in PERIOD
        assert delta == ([9, 20] if known else [0, 0]), (name, delta)
        assert (old["period"], direct["period"]) == ((278, 279) if known else (278, 278))
        different += int(known)
        report["cases"][name] = dict(edition=ref["edition"], expected=ref["expected"], original=old,
                                     rust=direct, maxDeltaPt=diff, channelDifferences=delta, costs=costs)
    print("language differences", wrong, "period differences", different)
    if not args.capture_before:
        baseline = json.loads((Path(__file__).parent.parent / "results/config/editions-before.json").read_text())
        assert baseline["fonts"] == report["fonts"]
        for name, result in report["cases"].items():
            old = baseline["cases"][name]
            for host in ("original", "rust"):
                for k in ("origins", "text", "tagged", "paint", "operators", "period"):
                    case = name.rsplit("-", 1)[0]
                    layout_changed = host == "rust" and not args.period_control
                    if layout_changed and case in (PERIOD | {"legacy"}) and k == "operators":
                        assert original_operators(dirs["rust"] / (name + ".pdf")) == old[host][k], name
                    elif layout_changed and case in PERIOD and k in ("paint", "period"):
                        assert result[host][k] == old["original"][k], (name, k)
                    else:
                        assert result[host][k] == old[host][k], (host, name, k)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--capture-before", action="store_true", help="require the original 20 language discrepancies")
    parser.add_argument("--period-control", action="store_true", help="require eight differing dots before #2570")
    result = parser.parse_args()
    evidence = compare(result)
    with result.out.open("x", encoding="utf-8") as file:
        json.dump(evidence, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")
