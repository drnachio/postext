"""Audit running text against the fonts and glyph IDs actually embedded in the PDF."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

import pymupdf

ROOT = Path(__file__).resolve().parents[3]
CLI = ROOT / "packages/postext-cli"
ROMAN = "Open Sans"
KOREAN = "Noto Sans KR"
TITLE = "첫 번째 장"
PARA = "한지는 닥나무 껍질로 만든 종이입니다. 손으로 한 장씩 뜬 종이를 말려 책을 만들고 오래 간직합니다."
TWO = "# " + TITLE + "\n\n" + (PARA + "\n\n") * 72
ONE = "# " + TITLE + "\n\n" + PARA + "\n"
ENGLISH = "# The first chapter\n\nA short paragraph.\n"


def slot(side, content, family, parity="all", weight=600):
    head = side == "header"
    element = dict(kind="text", id="custom", parity=parity, content=content, fontFamily=family,
                   fontWeight=weight, fontSize=dict(value=8, unit="pt"), italic=False,
                   placement=dict(anchor=dict(to="container", edge="bottom-left" if head else "top-left"),
                                  offset=dict(y=dict(value=-16 if head else 16, unit="pt")),
                                  size=dict(width="auto", height="auto")))
    return {side: {"elements": [element]}}


def cases():
    yield "default", TWO, "ko", {}
    yield "mixed", TWO, "en", {}
    latin = TWO.replace("# " + TITLE, "# A short chapter")
    yield "body-only", "---\ntitle: " + TITLE + "\n---\n\n" + latin, "ko", {"headings": {"fontFamily": ROMAN}}
    yield "latin-heading", latin, "ko", {"headings": {"fontFamily": ROMAN}}
    yield "latin", ENGLISH, "en", {}
    yield "explicit-header", ONE, "ko", slot("header", TITLE, ROMAN)
    yield "explicit-footer", ONE, "ko", slot("footer", TITLE, ROMAN)
    yield "authored-coverage", ONE, "ko", slot("header", TITLE, KOREAN, weight=700)
    yield "weight-gap", ONE, "ko", slot("header", TITLE, KOREAN)
    yield "absent", ONE, "ko", slot("header", TITLE, ROMAN, "even")
    yield "disabled", TWO, "ko", {"header": {"elements": []}}
    yield "unavailable", ENGLISH, "en", slot("footer", TITLE, ROMAN)


def prepare(work, markdown, locale, options):
    heading = "The first chapter" if markdown == ENGLISH else TITLE
    family = ROMAN if markdown == ENGLISH else KOREAN
    config = dict(bodyText=dict(fontFamily=family), headings=dict(fontFamily=family))
    config.update(options)
    manifest = dict(version=2, id="repro-ko-header", locale=locale,
                    name="한지 테스트 문서" if locale == "ko" else "First book",
                    chapters=[dict(file="01.md", title=heading)], config=config)
    (work / "book/preset.json").write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf-8")
    (work / "book/01.md").write_text(markdown, encoding="utf-8")


def inspect(path):
    with pymupdf.open(path) as doc:
        pages = []
        for page in doc:
            bands = dict(header=[], footer=[])
            for run in page.get_texttrace():
                y = run["bbox"][1]
                band = "header" if y < 50 else "footer" if y > page.rect.height - 50 else None
                if band is None:
                    continue
                chars = run["chars"]
                bands[band].append(dict(font=re.sub(r"-[0-9]+$", "", run["font"]),
                                        text="".join(chr(c[0]) for c in chars),
                                        missing=sum(c[1] == 0 for c in chars)))
            pages.append(bands)
        return pages


def run(host, cmd, work, fonts, op):
    env = {**os.environ, "POSTEXT_ENGINE":host, "POSTEXT_THREADS":"1", "POSTEXT_CACHE_DIR":str(work / "cache")}
    if host == "rust":
        env["PATH"] = ""
    args = [*cmd, op, "book", "--json", "--offline"]
    if fonts:
        args += ["--font-dir", fonts]
    target = work / "out.pdf"
    if op == "check":
        args += ["--strict"]
    else:
        target.unlink(missing_ok=True)
        args += ["-o", target]
    start = time.perf_counter_ns()
    proc = subprocess.run(args, cwd=work, env=env, capture_output=True)
    total = (time.perf_counter_ns() - start) / 1e6
    if proc.returncode not in (0, 3) or (op == "pdf" and proc.returncode != 0):
        raise RuntimeError(f"{host} {op} returned {proc.returncode} {proc.stderr[:300]!r} {proc.stdout[:200]!r}")
    report = json.loads(proc.stdout)
    assert report["exitCode"] == proc.returncode
    result = dict(exit=proc.returncode, pages=report["pages"], elapsedMs=total,
                  layoutMs=report["timings"]["layout"], warnings=[
                      [w["kind"], w["severity"], w["message"]] for w in report["warnings"]])
    if op == "pdf":
        result["bands"] = inspect(target)
        assert len(result["bands"]) == result["pages"]
    else:
        result["fallbacks"] = report["fonts"]["fallbacks"]
        result["passed"] = report["check"]["passed"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("fonts", type=Path, help="directory with the three Noto Sans KR static weights")
    parser.add_argument("out", type=Path)
    parser.add_argument("--bun", type=Path, default=CLI / "node_modules/.bin/bun")
    parser.add_argument("--hosts", nargs="+", choices=("wasm", "native", "rust"), default=["wasm", "native", "rust"])
    args = parser.parse_args()
    fonts = args.fonts.resolve()
    sources = [*sorted(fonts.glob("*.ttf")), CLI / "fonts/OpenSans-600.ttf"]
    assert len(sources) >= 2
    checksums = {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sources}
    results = dict(fonts=checksums, pymupdf=pymupdf.__version__, hosts={})
    with tempfile.TemporaryDirectory() as root:
        work = Path(root)
        (work / "book").mkdir()
        # A known static variant can be unavailable offline. Never depend
        # on a contributor's font catalogue for this distinction.
        catalogue = work / "cache/fonts/noto-sans-kr"
        catalogue.mkdir(parents=True)
        meta = dict(available=True, weights=list(range(100, 1000, 100)), styles=["normal"],
                    variable=True, defSubset="latin", v=3, checkedAt=0)
        (catalogue / "meta.json").write_text(json.dumps(meta), encoding="utf-8")
        for host in args.hosts:
            cmd = [args.program.resolve()] if host == "rust" else [args.bun.resolve(), CLI / "src/main.ts"]
            rows = {}
            for name, md, locale, config in cases():
                prepare(work, md, locale, config)
                rows[name] = {op: run(host, cmd, work, None if name == "unavailable" else fonts, op)
                              for op in ("check", "pdf")}
                check, pdf = rows[name].values()
                assert check["pages"] == pdf["pages"]
                missing = sum(r["missing"] for p in pdf["bands"] for runs in p.values() for r in runs)
                print(host, name, check["pages"], check["exit"], missing, [w[0] for w in check["warnings"]], flush=True)
            results["hosts"][host] = rows
    with args.out.open("x", encoding="utf-8") as file:
        json.dump(results, file, ensure_ascii=False, indent=2, allow_nan=False)
        file.write("\n")


if __name__ == "__main__":
    main()
