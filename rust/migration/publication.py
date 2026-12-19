#!/usr/bin/env python3
"""Measure a fresh process for each publication. Use an empty output directory."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
BOOK = ROOT / "docs/examples/open-bundle/lantern.postext"
CASES = {
    "page.svg": ["image", "--page", "1"],
    "page.png": ["image", "--page", "1"],
    "page.jpeg": ["image", "--page", "1"],
    "page.webp": ["image", "--page", "1"],
    "book.html": ["html"],
    "book.pdf": ["pdf"],
    "fixed.epub": ["epub", "--layout", "fixed"],
    "flow.epub": ["epub", "--layout", "reflowable"],
    "semantic.docx": ["docx", "--variant", "semantic"],
    "formatted.docx": ["docx", "--variant", "formatted"],
    "facsimile.docx": ["docx", "--variant", "facsimile"],
    "book.idml": ["idml"],
    "article.xml": ["jats"],
    "book.xml": ["bits"],
    "book.brf": ["brf"],
    "book.pef": ["brf"],
}


def measure(command, dest, env):
    stdout = dest.with_suffix(".stdout")
    stderr = dest.with_suffix(".stderr")
    with stdout.open("wb") as out, stderr.open("wb") as err:
        start = time.perf_counter_ns()
        with subprocess.Popen(command, stdout=out, stderr=err, cwd=ROOT, env=env) as process:
            if hasattr(os, "wait4"):
                _, status, usage = os.wait4(process.pid, 0)
                process.returncode = os.waitstatus_to_exitcode(status)
                peak = int(usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1))
            else:
                process.wait()
                peak = None
        elapsed = (time.perf_counter_ns() - start) / 1e6
    if process.returncode:
        raise RuntimeError(f"{command[1:]} failed with {process.returncode}\n{stderr.read_text()[-800:]}\n{stdout.read_text()[-400:]}")
    data = json.loads(stdout.read_text())
    assert data["ok"] and dest.is_file()
    with dest.open("rb") as stream:
        head = stream.read(1024)
    if dest.suffix == ".svg":
        assert b"<svg" in head
    for ext, signature in {".png": b"\x89PNG", ".jpeg": b"\xff\xd8", ".webp": b"RIFF",
                           ".epub": b"PK", ".docx": b"PK", ".idml": b"PK", ".pdf": b"%PDF"}.items():
        if dest.suffix == ext:
            assert head.startswith(signature)
    return dict(wallMs=elapsed, peakKiB=peak, bytes=dest.stat().st_size,
                stages=data.get("timings"), warnings=len(data.get("warnings", [])),
                version=data.get("version"), pages=data.get("pages"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--command", type=Path, help="Native command to compare against the original CLI")
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--cases", nargs="+", choices=list(CASES))
    args = parser.parse_args()
    if args.cases is None:
        # The 1.149.1 image command defaults to PNG for an unrecognized suffix.
        args.cases = [name for name in CASES if args.command or name != "page.svg"]
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    assert args.runs > 0
    env = dict(os.environ, SOURCE_DATE_EPOCH="1704067200")
    if args.command:
        env["PATH"] = ""
        command = [str(args.command.resolve())]
    else:
        command = [str(ROOT / "packages/postext-cli/node_modules/.bin/bun"), "packages/postext-cli/src/main.ts"]
    report = dict(platform=platform.system(), cpu=platform.machine(),
                  inputSHA256=hashlib.sha256(BOOK.read_bytes()).hexdigest(),
                  backend="rust" if args.command else "bun", samples={name: [] for name in args.cases})
    if not args.command:
        report["bun"] = subprocess.check_output([command[0], "--version"], text=True).strip()
    for iteration in range(args.runs):
        for name in args.cases:
            commands = CASES[name]
            folder = args.out / name
            folder.mkdir(exist_ok=True)
            dest = folder / name
            item = measure(command + [commands[0], str(BOOK), *commands[1:], "--json", "--offline", "-o", str(dest)], dest, env)
            print(iteration + 1, name, round(item["wallMs"], 2), item["bytes"], flush=True)
            report["samples"][name].append(item)
            (args.out / "publication.json").write_text(json.dumps(report, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
