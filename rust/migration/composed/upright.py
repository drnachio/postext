"""Check cell origins and actual embedded outlines in both hosts and Rust."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
from io import BytesIO
import json
from pathlib import Path
import re
import runpy

shared = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))
compare, timings = shared["compare"], shared["timings"]
PIN = "7c7820f143c6644b6ac7e810bd55a4855eca17f461e95b6617a4112d45cc7cb2"
COMPANIONS = "80a005d6c666805888ecabbe1a611074e50cffdd1bccab7698b7c4a2e7c665b0"


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def records(path, count, pin=None):
    data = path.read_bytes()
    if pin:
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        check(hashlib.sha256(body).hexdigest() == pin, path)
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    check(len(result) == len(rows) == count, path)
    return result


def source(row, found):
    key, text = row["key"], row["observed"]["text"][0][1]
    lo, hi = row["observed"]["ranges"][0]
    doc = row["markdown"].encode("utf-16-le")[lo * 2:hi * 2]
    base = found["cells"][:-4] if key.endswith("-ruby") else found["cells"]
    pieces = []
    end = 0
    for *_, start, stop, advance in base:
        check(0 <= start < stop <= hi - lo, "UTF-16", key, start, stop)
        if stop == end:
            continue
        check(start >= end, "source order", key, start, stop)
        pieces.append(doc[start * 2:stop * 2].decode("utf-16-le"))
        end = stop
    check("".join(pieces) == text, "source", key, pieces, text)


def outline(face, gid):
    # Subsetting renumbers glyphs. Compare flattened TrueType coordinates,
    # contour ends and on-curve flags independently of subset names and ids.
    name = face.getGlyphOrder()[gid]
    table = face["glyf"]
    points, ends, flags = table[name].getCoordinates(table)
    return (face["head"].unitsPerEm, tuple(points), tuple(ends), bytes(f & 1 for f in flags))


def printed(path, key):
    from fontTools.ttLib import TTFont
    import pymupdf
    with pymupdf.open(path / (key + ".pdf")) as file:
        check(len(file) == 1, key)
        page = file[0]
        fonts = {}
        for ref, _, _, name, *_ in page.get_fonts():
            name = name.split("+")[-1]
            if name not in fonts:
                fonts[name] = TTFont(BytesIO(file.extract_font(ref)[3]))
        glyphs, chars = [], []
        for run in page.get_texttrace():
            for cp, gid, (x, y), _ in run["chars"]:
                chars.append(chr(cp))
                if gid >= 0:
                    glyphs.append((x, y, int(run["dir"][1]), gid == 0, outline(fonts[run["font"]], gid)))
        hashes = []
        for dpi in (72, 144, 288):
            pix = page.get_pixmap(dpi=dpi)
            hashes.append(hashlib.sha256(pix.samples_mv).hexdigest())
        return glyphs, "".join(chars), hashes


def near(a, b):
    return abs(a[0] - b[0]) < 0.0001 and abs(a[1] - b[1]) < 0.0001


def require_page(key, source, cell_text, before, after, flags):
    # The PDF must still encode the authored Unicode, including the
    # characters for which the drawing uses other outlines.
    text = source["observed"]["text"][0][1]
    check(cell_text == text + ("せんせい" if key.endswith("-ruby") else ""), key, cell_text, text)
    vertical, family, region, example = key.split("-")
    difference = set(flags)
    if "encoded" in difference:
        if example == "quotes":
            check(vertical == "v" and region in {"mainland", "japan"}, key)
        else:
            check(vertical == "v" and region == "japan" and
                  example in {"full", "reversed", "doubleBang", "doubleAsk", "explicit", "mixed"}, key)
        difference.remove("encoded")
    if "length" in difference:
        check(example in {"accent", "combining", "decomposed", "two"}, key)
        check(len(before) == len(after) + 1 and difference == {"length", "72", "144", "288"}, key, flags)
        return
    if "position" in difference:
        # A WMode 1 reader can truncate half a unit of an odd CID width.
        # Only accept that precise, positive x shift in the old host.
        check(vertical == "v" and (family, example) in {
            ("3", "forced"), ("0", "acute"), ("1", "acute"), ("2", "acute"),
            ("0", "ligature"), ("3", "ligature")}, key)
        shift = source["config"]["bodyText"]["fontSize"]["value"] / 2000
        for a, b in zip(before, after, strict=True):
            if not near(a, b):
                check(abs(a[0] - b[0] - shift) < 0.0001 and abs(a[1] - b[1]) < 0.0001, key, a[:3], b[:3])
        difference.remove("position")
    check(not difference, key, flags)


def equivalent(rows, hashes):
    # Require the same physical cell for equivalent input spellings.
    # Preserve the different authored source intervals on each side.
    pairs = 0
    for key, row in rows.items():
        name = key.split("-")[-1]
        other = {"decomposed": "acute", "two": "voiced"}.get(name)
        if other is None:
            continue
        counterpart = key.removesuffix(name) + other
        check(hashes[key] == hashes[counterpart], "canonical image", key)
        for a, b in zip(row["cells"], rows[counterpart]["cells"], strict=True):
            check(a[:5] == b[:5] and a[7] == b[7], "canonical geometry", key, a, b)
        pairs += 1
    check(pairs == 24, "equivalent pairs")
    return pairs


def pdf_report(paths, rows, control, require, companions):
    import fontTools
    import pymupdf
    counts, differences = Counter(), []
    hashes = {}
    for key, row in rows.items():
        left = printed(paths[0], key)
        check(left == printed(paths[1], key), "1.x PDF", key)
        expected, host_text, raster = left
        actual, native_text, pixels = printed(paths[2], key)
        counts["hostGlyphZero"] += sum(g[3] for g in expected)
        check(not any(g[3] for g in actual), "uncovered", key)
        flags = []
        if native_text != host_text:
            flags.append("encoded")
        for dpi, a, b in zip((72,144,288), raster, pixels, strict=True):
            counts[f"identical{dpi}dpi"] += a == b
            if a != b:
                flags.append(str(dpi))
        if len(expected) != len(actual):
            flags.append("length")
        for g, cell in zip(actual, row["cells"], strict=True):
            counts["glyphs"] += 1
            counts["display"] += near(g, cell) and g[2] == cell[2]
            if (not near(g, cell) or g[2] != cell[2]) and "display" not in flags:
                flags.append("display")
        if len(expected) == len(actual):
            for a, b in zip(expected, actual, strict=True):
                counts["compared"] += 1
                for field, equal in (("position", near(a, b)), ("turn", a[2] == b[2]), ("outline", a[4] == b[4])):
                    counts[field] += equal
                    if not equal and field not in flags:
                        flags.append(field)
        if require:
            require_page(key, control[key], native_text, expected, actual, flags)
            hashes[key] = pixels
        if flags:
            differences.append([key, *flags])
    if require and companions:
        counts["equivalentPairs"] = equivalent(rows, hashes)
    return {"reader": pymupdf.__version__, "fontTools": fontTools.__version__,
            "counts": dict(counts), "differences": differences}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--pdf", nargs=3, type=Path, metavar=("WASM", "ADDON", "RUST"))
    parser.add_argument("--companions", action="store_true", help="compare the 304 cluster and number controls")
    parser.add_argument("--require-display", action="store_true", help="enforce every native PDF origin and turn")
    parser.add_argument("--require", action="store_true", help="enforce all outlines, sources and recorded exceptions")
    args = parser.parse_args()
    args.require_display |= args.require
    if args.require_display and not args.pdf:
        parser.error("physical checks need --pdf")
    count, pin = (304, COMPANIONS) if args.companions else (376, PIN)
    control, addon = records(args.wasm, count, pin), records(args.addon, count, pin)
    rows = records(args.rust, count)
    check(list(control) == list(rows), "case order")
    counts, differences = Counter(), []
    for key, row in control.items():
        found = rows[key]
        check(found["missing"] == 0, key)
        source(row, found)
        check(set(row["observed"]) == set(found["observed"]), key)
        for field, value in row["observed"].items():
            match = compare(value, found["observed"][field], field)
            if match:
                differences.append([key, *match])
            counts[field] += not match
    result = {"observations": pin, "cases": len(rows),
              "matches": len(rows) - len({d[0] for d in differences}),
              "fields": counts, "differences": differences, "costs": timings(control, addon, rows)}
    if args.pdf:
        result["pdf"] = pdf_report(args.pdf, rows, control, args.require, args.companions)
        print(result["pdf"]["counts"])
        if args.require_display:
            pdf = result["pdf"]["counts"]
            check(result["matches"] == count and pdf["hostGlyphZero"] == 0, "source or control change")
            check(pdf["display"] == pdf["glyphs"] and pdf["glyphs"] >= (2845 if args.companions else 3794), "physical PDF origins", pdf)
    print(result["matches"], "matching lines", dict(counts))
    with args.output.open("x") as stream:
        json.dump(result, stream, indent=2, allow_nan=False)
        stream.write("\n")


if __name__ == "__main__":
    main()
