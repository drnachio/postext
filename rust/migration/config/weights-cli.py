"""Check offline catalogue semantics and the selected PDF cut independently."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import tempfile

import pymupdf
import fontTools
from fontTools.ttLib import TTFont
from running import CLI, KOREAN, ONE, TITLE, prepare, run, slot


def footprint(path):
    with pymupdf.open(path) as doc:
        assert len(doc) == 1
        page = doc[0]
        xref = next(f[0] for f in page.get_fonts() if "NotoSansKR-Bold" in f[3])
        font = TTFont(io.BytesIO(doc.extract_font(xref)[-1]))
        lines = []
        for span in page.get_texttrace():
            if span["bbox"][1] >= 50:
                continue
            for cp, gid, xy, _ in span["chars"]:
                # CIDs are remapped independently in each font subset.
                glyph = font.getGlyphName(gid)
                coords, ends, flags = font["glyf"][glyph].getCoordinates(font["glyf"])
                data = [list(coords), list(ends), list(flags)]
                outline = hashlib.sha256(json.dumps(data).encode("ascii")).hexdigest()
                advance = font["hmtx"][glyph][0]
                lines.append(dict(text=chr(cp), gid=gid, xy=list(xy), outline=outline, advance=advance))
        assert "".join(c["text"] for c in lines) == TITLE
        assert all(c["gid"] for c in lines)
        return lines


def check(work, host, cmd, fonts):
    prepare(work, ONE, "ko", slot("header", TITLE, KOREAN))
    meta = work / "cache/fonts/noto-sans-kr/meta.json"
    meta.parent.mkdir(parents=True, exist_ok=True)
    records = {}
    geometry = None
    for name in ("unknown", "listed", "absent", "other-style", "other-weight"):
        meta.unlink(missing_ok=True)
        if name != "unknown":
            data = dict(available=True, weights=[400, 500, 600, 700], styles=["normal"], checkedAt=0, v=3)
            if name == "absent":
                data["absent"] = ["600-normal"]
            if name == "other-style":
                data["styles"] = ["italic"]
            if name == "other-weight":
                data["weights"].remove(600)
            meta.write_text(json.dumps(data), encoding="utf-8")
        status = run(host, cmd, work, fonts, "check")
        proof = run(host, cmd, work, fonts, "pdf")
        actual = footprint(work / "out.pdf")
        geometry = actual if geometry is None else geometry
        assert geometry == actual, (host, name, actual)
        listed = name == "listed"
        assert status["exit"] == (3 if listed else 0) and status["passed"] != listed, (host, name, status)
        assert [w[0] for w in status["warnings"]] == (["fontFallback"] if listed else [])
        [face] = status["fallbacks"]
        assert face["kind"] == ("faceNotLoaded" if listed else "faceSubstituted")
        assert face["expected"] != listed and face["page"] == "1"
        assert face["requested"] == dict(family=KOREAN, weight=600, style="normal")
        assert face["resolved"] == dict(family=KOREAN, weight=700, style="normal", source="font-dir")
        assert all(r["font"] == "NotoSansKR-Bold" for r in proof["bands"][0]["header"])
        records[name] = dict(check=status, pdf=proof)
    return dict(records=records, header=geometry)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("fonts", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--capture-legacy", action="store_true", help="enforce the 0.848 pt discrepancy before #2568")
    parser.add_argument("--bun", type=Path, default=CLI / "node_modules/.bin/bun")
    args = parser.parse_args()
    fonts = args.fonts.resolve()
    files = {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(fonts.glob("*.ttf"))}
    assert set(files) == {f"{weight}-normal.ttf" for weight in [400, 500, 700]}
    report = dict(fonts=files, pymupdf=pymupdf.__version__, fonttools=fontTools.__version__, hosts={})
    with tempfile.TemporaryDirectory() as root:
        work = Path(root)
        (work / "book").mkdir()
        for host in ("wasm", "native", "rust"):
            cmd = [args.program.resolve()] if host == "rust" else [args.bun.resolve(), CLI / "src/main.ts"]
            report["hosts"][host] = check(work, host, cmd, fonts)
    expected = report["hosts"]["wasm"]
    for host, result in report["hosts"].items():
        for name, control in expected["records"].items():
            assert result["records"][name]["check"]["fallbacks"] == control["check"]["fallbacks"]
        # A number in a subset is local to that file. Compare the actual
        # embedded curves and retain the independent origin control (#2568).
        error = 0
        for a, b in zip(result["header"], expected["header"], strict=True):
            assert (a["text"], a["outline"]) == (b["text"], b["outline"]), host
            if a["text"] != " ":
                assert a["advance"] == b["advance"], host
            delta = max(abs(x - y) for x, y in zip(a["xy"], b["xy"], strict=True))
            error = max(error, delta)
        if args.capture_legacy and host == "rust":
            assert abs(error - .848) < .0001
            assert [(a["advance"], b["advance"]) for a, b in zip(result["header"], expected["header"])
                    if a["text"] == " "] == [(227, 280), (227, 280)]
        else:
            assert error < .0001 and all(a["advance"] == b["advance"] for a, b in zip(result["header"], expected["header"]))
        print(host, len(result["records"]), "maximum header origin difference in pt", error)
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(report, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main()
