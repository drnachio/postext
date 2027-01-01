#!/usr/bin/env python3
"""Compare two native Braille writers on every public archive, offline."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
from itertools import zip_longest
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
VALIDATORS = runpy.run_path(str(HERE / "native-validators.py"))
LITERARY = runpy.run_path(str(HERE / "braille-literary.py"))


def render(exe, source, folder):
    outputs = {}
    for fmt in ("brf", "pef"):
        dest = folder / ("book." + fmt)
        result = subprocess.run(
            [exe, fmt, source, "--offline", "-o", dest], stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE, env={**os.environ, "PATH": "", "SOURCE_DATE_EPOCH": "0"},
        )
        if result.returncode:
            raise ValueError(f"{source}: {fmt} from {exe} failed: {result.stderr[-400:]!r}")
        data = dest.read_bytes()
        dest.unlink()
        if not data:
            raise ValueError(f"{source}: empty {fmt} from {exe}")
        outputs[fmt] = data.decode("ascii" if fmt == "brf" else "utf-8")
    # Reconstruct BRF independently from PEF on each side before comparing either.
    LITERARY["page_structure"](outputs)
    return outputs


def rows(pef):
    doc = ElementTree.fromstring(pef)
    return [[r.text or "" for r in page.findall("{*}row")] for page in doc.findall(".//{*}page")]


def compare(args, key):
    source = VALIDATORS["BOOKS"] / key
    with tempfile.TemporaryDirectory() as work:
        before = render(args.before, source, Path(work))
        after = render(args.after, source, Path(work))
        if args.match and after != render(args.match, source, Path(work)):
            raise ValueError(f"{key}: current files differ from {args.match}")
    sums = [hashlib.sha256(source.read_bytes()).hexdigest()]
    for book in (before, after):
        for fmt in ("brf", "pef"):
            sums.append(hashlib.sha256(book[fmt].encode()).hexdigest())
    if before == after:
        return sums, None
    left, right = rows(before["pef"]), rows(after["pef"])
    changed, first = 0, None
    for p, (a, b) in enumerate(zip_longest(left, right, fillvalue=[]), start=1):
        for r, (old, new) in enumerate(zip_longest(a, b), start=1):
            if old != new:
                changed += 1
                if first is None:
                    first = [p, r]
    return sums, {
        "book": Path(key).as_posix(), "pages": [len(left), len(right)], "changedRows": changed,
        "firstPageAndRow": first, "formats": [fmt for fmt in ("brf", "pef") if before[fmt] != after[fmt]],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--match", type=Path, help="require both outputs to equal this additional native build")
    parser.add_argument("--against", type=Path, help="verify the complete report, including both byte streams")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if os.environ.get("ONLY") or os.environ.get("EVERY"):
        parser.error("unset ONLY and EVERY for a full corpus comparison")
    args.before = args.before.resolve(strict=True)
    args.after = args.after.resolve(strict=True)
    if args.match:
        args.match = args.match.resolve(strict=True)
    keys = VALIDATORS["books"]()
    if not keys:
        parser.error("no public books")
    digest = hashlib.sha256()
    changed = []
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for key, (sums, change) in zip(keys, pool.map(lambda key: compare(args, key), keys), strict=True):
            digest.update((Path(key).as_posix() + "\0" + "".join(sums) + "\n").encode())
            if change:
                changed.append(change)
    report = {"books": len(keys), "sha256": digest.hexdigest(), "changes": changed}
    if args.against and report != json.loads(args.against.read_text(encoding="utf-8")):
        raise SystemExit("Braille input or output changed. Review the report without --against.")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
