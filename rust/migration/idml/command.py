"""Check both command reports and expanded books against untouched 1.x runs."""
import argparse
import io
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import time
import zipfile
from archive import verify
from books import project
from measure import BASELINE, ROOT, compare, digest, read
from replay import raw_asset

CASES = {
    "auto": (0, ["reference.idml"]),
    "flow": (0, ["reference.idml", "--layout", "flow", "--no-masters", "--name", "Las luces", "--locale", "es"]),
    "review": (0, ["reference.idml", "--layout", "pages", "--conditions", "all", "--changes", "reject",
                   "--hidden", "--non-printing", "--pasteboard", "--report"]),
    "folder": (0, ["links.idml", "--conditions", "visible", "--links", "images"]),
    "beside": (0, ["loose/links.idml"]),
    "partial": (0, ["links.idml", "--links", "override"]),
    "font": (0, ["shop.zip", "--document", "Shop/Book.IDML"]),
    "prefer": (0, ["shop.zip", "--document", "Shop/Book.IDML", "--font-dir", "faces"]),
    "links": (0, ["shop.zip", "--document", "Shop/older/Copy.idml"]),
    "override": (0, ["shop.zip", "--document", "Shop/older/Copy.idml", "--links", "override"]),
    "only": (0, ["only.zip"]),
    "font-override": (0, ["only.zip", "--font-dir", "faces", "--links", "override"]),
    "links-override": (0, ["only.zip", "--links", "override"]),
    "which": (2, ["shop.zip"]),
    "empty": (1, ["no-idml.zip"]),
    "missing": (2, ["shop.zip", "--document", "Bad.idml"]),
    "bare": (2, ["reference.idml", "--document", "Bad.idml"]),
    "many": (2, ["links.idml", "reference.idml"]),
    "unknown": (1, ["links.idml", "--links", "unknown"]),
}


def setup(args):
    verify(args.delivery)
    work = args.out
    work.mkdir()
    for path in ("loose/Links", "images", "override", "faces/sub", "output"):
        (work / path).mkdir(parents=True, exist_ok=True)
    src = ROOT / "packages/postext-idml"
    for src_name, dest in [("src/__fixtures__/reference.idml", "reference.idml"),
                           ("src/__fixtures__/corpus/book-flow.idml", "links.idml"),
                           ("src/__fixtures__/corpus/book-flow.idml", "loose/links.idml"),
                           ("corpus/pictures/sea.png", "images/sea.png"),
                           ("corpus/pictures/lamp.png", "images/lamp.png"),
                           ("corpus/pictures/lamp.png", "loose/Links/lamp.png"),
                           ("corpus/pictures/sea.png", "loose/sea.png"),
                           ("corpus/pictures/lamp.png", "override/sea.png")]:
        shutil.copyfile(src / src_name, work / dest)
    font = ROOT / "apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf"
    shutil.copyfile(font, work / "faces/sub/preferred.ttf")
    shutil.copyfile(args.delivery / "wasm/shop.zip", work / "shop.zip")
    # A controlled family change makes the named user font and the
    # delivery file compete for the same regular face.
    book = io.BytesIO()
    with zipfile.ZipFile(work / "links.idml") as src, zipfile.ZipFile(book, "w") as out:
        for path in src.namelist():
            data = src.read(path)
            if path.endswith(".xml"):
                data = data.replace(b'PostScriptName="Georgia"', b'PostScriptName="Amiri-Regular"')
                data = data.replace(b"Georgia", b"Amiri")
            out.writestr(zipfile.ZipInfo(path), data)
    for name in ("only", "no-idml"):
        with zipfile.ZipFile(work / (name + ".zip"), "x") as archive:
            if name == "only":
                archive.writestr(zipfile.ZipInfo("Book/Title.idml"), book.getvalue())
                archive.writestr(zipfile.ZipInfo("Book/Document fonts/packaged.ttf"), font.read_bytes())
                archive.writestr(zipfile.ZipInfo("Book/Links/lamp.png"), (work / "images/lamp.png").read_bytes())
                archive.writestr(zipfile.ZipInfo("Book/Links/sea.png"), (work / "images/sea.png").read_bytes())
            archive.writestr(zipfile.ZipInfo("Book/Title.indd"), b"unread")


def expand(path):
    if path.is_file():
        return project(path)
    files = {f.relative_to(path).as_posix(): raw_asset(f.read_bytes()) for f in path.rglob("*")
             if f.is_file() and f.name != "preset.json"}
    return dict(manifest=read(path / "preset.json"), files=files, warnings=[])


def execute(exe, env, work, name, iterations):
    status, opts = CASES[name]
    suffix = "" if name == "folder" else ".postext"
    dest = "output/" + name + suffix
    path = work / dest
    params = ["import-idml", *opts, "--offline", "--json", "--no-auto-thumbnail", "-o", dest]
    samples = []
    first = None
    for _ in range(iterations):
        start = time.perf_counter_ns()
        process = subprocess.run([*exe, *params], cwd=work, env=env, capture_output=True, timeout=90)
        samples.append((time.perf_counter_ns() - start) / 1e6)
        if process.returncode != status:
            raise RuntimeError(f"{name} returned {process.returncode} instead of {status}: {process.stderr[:340]!r}")
        record = json.loads(process.stdout)
        if record["exitCode"] != status or bool(record["ok"]) != (status == 0) or path.exists() != (status == 0):
            raise ValueError(f"{name} has inconsistent status")
        record.pop("timings")
        record.pop("engine", None)
        files = record.pop("files", None)
        if files is not None and (suffix or files != sum(f.is_file() for f in path.rglob("*"))):
            raise ValueError("incorrect folder inventory count")
        for item in record["outputs"]:
            if "bytes" in item and item.pop("bytes") != path.stat().st_size:
                raise ValueError("incorrect length")
        actual = dict(record=record, project=expand(path) if not status else None)
        if first is None:
            first = actual
        if actual != first:
            raise ValueError(f"{name} changed across iterations")
    return first, samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("delivery", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--iterations", type=int, default=1)
    parser.add_argument("--engine", choices=["native", "wasm"], default="wasm")
    args = parser.parse_args()
    if args.iterations < 1 or bool(args.program) != bool(args.reference):
        raise ValueError("supply a positive count and both --program and --reference for a comparison")
    setup(args)
    if args.program:
        exe = [args.program.resolve()]
        env = {"PATH": "", "HOME": str(args.out.resolve())}
        pins = read(BASELINE / "command-wasm.json")
        if pins["inputs"] != read(BASELINE / "command-native.json")["inputs"]:
            raise ValueError("host inputs disagree")
    else:
        root = ROOT / "packages/postext-cli"
        exe = [root / "node_modules/.bin/bun", root / "src/main.ts"]
        env = dict(os.environ, POSTEXT_ENGINE=args.engine, POSTEXT_THREADS="1")
        probe = 'import {activeEngineKind} from "postext";console.log(Bun.version,activeEngineKind())'
        runtime, backend = subprocess.check_output([exe[0], "-e", probe], env=env, cwd=root, text=True).split()
        if backend != args.engine:
            raise ValueError(f"{backend} loaded instead of {args.engine}")
    inputs = {p.relative_to(args.out).as_posix(): digest(p) for p in sorted(args.out.rglob("*")) if p.is_file()}
    if args.program and inputs != pins["inputs"]:
        raise ValueError("changed input bytes")
    failures = []
    cases = {}
    for key in CASES:
        case, samples = execute(exe, env, args.out, key, args.iterations if key in ("auto", "font", "links") else 1)
        path = args.out / (key + ".json")
        path.write_text(json.dumps(case, sort_keys=True, ensure_ascii=False, separators=(",", ":")))
        cases[key] = dict(samples=samples, sha256=digest(path))
        if args.program:
            original = args.reference / path.name
            for host in ("wasm", "native"):
                pinned = read(BASELINE / ("command-" + host + ".json"))["cases"][key]
                if digest(original) != pinned["sha256"]:
                    raise ValueError(f"{key} changed 1.x reference")
            failures.extend(compare(read(original), case, key))
    if failures:
        (args.out / "differences.json").write_text(json.dumps(failures, ensure_ascii=False, indent=2))
        raise ValueError(str(failures[:5]))
    print(json.dumps({"host": "rust" if args.program else "bun-" + args.engine, "platform": platform.platform(),
                      "runtime": None if args.program else runtime,
                      "inputs": inputs, "cases": cases}, indent=2))


if __name__ == "__main__":
    main()
