"""Check PDF metadata for offline project, parallel and standalone command paths."""
import argparse
import copy
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

import pymupdf as pdf
from running import CLI


def invoke(work, cmd, host, fonts, source, requested, parallel):
    output = work / "out.pdf"
    output.unlink(missing_ok=True)
    env = {**os.environ, "POSTEXT_ENGINE": host, "POSTEXT_THREADS": "1", "POSTEXT_CACHE_DIR": str(work / "cache")}
    if host == "rust":
        env["PATH"] = ""
    args = [*cmd, "pdf", source, "--json", "--offline", "--font-dir", fonts, "-o", output]
    if requested:
        args += ["--locale", requested]
    if parallel:
        args += ["--threads", "2"]
    proc = subprocess.run(args, cwd=work, env=env, capture_output=True)
    if proc.returncode:
        raise RuntimeError(f"{host} {source} {proc.returncode} {proc.stderr[:300]!r} {proc.stdout[:200]!r}")
    info = json.loads(proc.stdout)
    assert info["exitCode"] == 0
    with pdf.open(output) as doc:
        assert len(doc) == info["pages"]
        lang = doc.xref_get_key(doc.pdf_catalog(), "Lang")[1]
        xml = ET.fromstring(doc.get_xml_metadata())
        dc = [n.text for n in xml.findall(".//{http://purl.org/dc/elements/1.1/}language//"
                                          "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}li")]
        assert dc == [lang], (lang, dc)
        pages = [dict(paint=sha256(p.get_pixmap().samples).hexdigest(), text=p.get_text()) for p in doc]
    return dict(lang=lang, pages=pages, warnings=[w["kind"] for w in info["warnings"]])


def review(work, args):
    source = [json.loads(v) for v in args.inputs.read_text().splitlines()]
    result = {}
    book = work / "book"
    book.mkdir()
    (work / "loose.md").write_text("One page.\n")
    for v in source:
        if not v["accessible"]:
            continue
        key = v["name"].removesuffix("-tagged")
        manifest = copy.deepcopy(v["manifest"])
        parallel = key in ("current", "map")
        if parallel:
            groups = manifest["chapters"]
            for chapters in ([groups] if isinstance(groups, list) else groups.values()):
                chapters.append(dict(file="02.md", title="한지"))
            (book / "02.md").write_text("한지.\n", encoding="utf-8")
        (book / "preset.json").write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf-8")
        (book / "01.md").write_text(v["markdown"], encoding="utf-8")
        entry = result[key] = {"expected": v["expected"]}
        for host in ("wasm", "native", "rust"):
            cmd = [args.program.resolve()] if host == "rust" else [args.bun.resolve(), CLI / "src/main.ts"]
            entry[host] = invoke(work, cmd, host, args.fonts.resolve(), "book", v.get("requested"), False)
            if parallel and host != "rust":
                threaded = invoke(work, cmd, host, args.fonts.resolve(), "book", v.get("requested"), True)
                assert threaded == entry[host], (key, host, "parallel output changed")
            if key == "current":
                result.setdefault("loose", {})[host] = invoke(work, cmd, host, args.fonts.resolve(), "loose.md", None, False)
        assert entry["wasm"] == entry["native"]
        print(key, entry["wasm"]["lang"], entry["rust"]["lang"], v["expected"], flush=True)
    print("loose", [v["lang"] for v in result["loose"].values()])
    return result



def validate(data, capture_before, period_control):
    assert len(data) == 13
    for name, row in data.items():
        w, a, r = (row[host] for host in ("wasm", "native", "rust"))
        assert w == a and not w["warnings"] and not r["warnings"]
        assert [p["text"] for p in w["pages"]] == [p["text"] for p in r["pages"]]
        different = period_control and name in ("current", "front", "different-request", "map-fallback")
        assert (w["pages"] != r["pages"]) == different
        if name == "loose":
            assert (w["lang"], r["lang"]) == ("en-US", "en")
            continue
        assert r["lang"] == row["expected"]
        prior = {"hyphenation": "de", "precedence": "ja", "explicit": "es-MX"}.get(name, "en-US")
        assert w["lang"] == (prior if capture_before else row["expected"]), name
    if not capture_before and period_control:
        baseline = json.loads((Path(__file__).parent.parent / "results/config/editions-cli-before.json").read_text())
        for name, row in data.items():
            for h in ("wasm", "native", "rust"):
                assert row[h]["pages"] == baseline[name][h]["pages"], (name, h)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("program", "fonts", "inputs", "out"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--bun", type=Path, default=CLI / "node_modules/.bin/bun")
    parser.add_argument("--capture-before", action="store_true", help="require the original PDF metadata")
    parser.add_argument("--period-control", action="store_true", help="require the original period differences")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as root:
        inspected = review(Path(root), args)
    validate(inspected, args.capture_before, args.period_control)
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(inspected, file, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
        file.write("\n")
