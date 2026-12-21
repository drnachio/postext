"""Re-record the 25 line-break witnesses without altering the reference."""
from argparse import ArgumentParser
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CLI = ROOT / "packages/postext-cli"
PIN = HERE.parent / "baseline/composed/line-break-books.json"


def record(folder, book, runs, bun):
    key = book["id"]
    source = ROOT / book["source"]
    if hashlib.sha256(source.read_bytes()).hexdigest() != book["sha256"]:
        raise ValueError(f"{key} input differs from the original book")
    local = folder / (key + ".postext")
    shutil.copyfile(source, local)
    with (folder / (key + ".json")).open("xb") as result, (folder / (key + ".log")).open("xb") as log:
        subprocess.run(
            [bun, "scripts/bench-layout.ts", "--runs", str(runs), "--json", "--kp-dump",
             folder / (key + ".jsonl"), local],
            check=True, cwd=CLI, stdout=result, stderr=log,
            env=dict(os.environ, POSTEXT_ENGINE="wasm", POSTEXT_THREADS="1"),
        )


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new directory for the book copies and captures")
    parser.add_argument("--bun", type=Path, default=CLI / "node_modules/.bin/bun")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--inspect", action="store_true", help="check an existing recording without running Bun")
    args = parser.parse_args()
    folder = args.out.resolve()
    books = json.loads(PIN.read_text())["books"]
    if not args.inspect:
        if args.runs < 1:
            parser.error("at least one layout per book is required")
        folder.mkdir()
        for book in books:
            record(folder, book, args.runs, args.bun.absolute())

    differences = []
    calls, pages = 0, 0
    with (folder / "calls.ndjson").open("xb") if not args.inspect else open(os.devnull, "wb") as stream:
        for book in books:
            key = book["id"]
            [meta] = json.loads((folder / (key + ".json")).read_text())
            trace = (folder / (key + ".jsonl")).read_bytes()
            rows = [v for v in trace.splitlines() if v]
            actual = dict(vdt=meta["hash"], chapters=meta["chapters"], pages=meta["pages"],
                          calls=len(rows), trace=hashlib.sha256(trace).hexdigest(),
                          sha256=hashlib.sha256((folder / (key + ".postext")).read_bytes()).hexdigest())
            calls += len(rows)
            pages += meta["pages"]
            for field, value in actual.items():
                if value != book[field]:
                    differences.append((key, field, book[field], value))
            for line in rows:
                stream.write(line + b"\n")
    print(f"{len(books)} books, {pages} pages, {calls} calls, {len(differences)} differences")
    if differences:
        for change in differences:
            print(*change)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
