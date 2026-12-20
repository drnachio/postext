"""Measure one story crossing 100 to 5,000 multicolumn or stacked pages."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import subprocess
from verify import BASE, digest, traces


def controls(root, stack=False):
    suite, key = ("stackflow", "answer-32") if stack else ("columns", "next-paragraphs")
    for line in (BASE / f"{suite}.sha256").read_text().splitlines():
        expected, file = line.split()
        assert digest((root / file).read_bytes()) == expected, file
    return next(row for row in map(json.loads, traces(root / "inputs.ndjson")) if row["key"] == key)


def story(control, size, kind, stack=False):
    md = control["markdown"].split("\n")
    sep = "\n\n" if kind == "paragraphs" else "  \n"
    body = sep.join(f"Line {i}" for i in range(size * 6 - (3 if stack else 0)))
    # The release probe uses this key to select a timing slot.
    return dict(control, key="short", markdown="\n".join([*md[:2], body, *md[-2:]]))


def validate(layout, text, n, stack=False):
    def name(i):
        if i < 0 or i >= n:
            return None
        return ("cp0:a" if stack else "cp0:body") + (f"~{i}" if i else "")

    assert len(layout["pages"]) == n
    for i, page in enumerate(layout["pages"]):
        assert page["index"] == i and page["template"] == "p"
        last = i == n - 1
        if stack:
            frame, blank = page["frames"]
            assert not blank["lines"] and blank["overflowPx"] == 0
            assert blank["rect"] == (dict(x=119, y=221, width=650, height=126) if last
                                     else dict(x=0, y=0, width=1200, height=0))
            assert frame["rect"] == dict(x=119, y=83, width=650, height=126 if last else 290)
        else:
            frame, = page["frames"]
        assert frame["id"] == name(i) and frame["overflowPx"] == 0
        assert frame["continuedFrom"] == name(i - 1) and frame["continuesTo"] == name(i + 1)
        assert len(frame["lines"]) == len(page["lines"]) == (3 if last and stack else 6)
        for j, line in enumerate(frame["lines"]):
            word, start, end, bounds, _, hyphen = line
            assert word == f"Line {i * 6 + j}" and not hyphen and text[start:end] == word
            assert page["lines"][j] == line[:4]
            assert abs(bounds["x"] - (frame["rect"]["x"] + (0 if stack else j // 3) * 466)) < 1e-8
            assert abs(bounds["y"] - (frame["rect"]["y"] + (j if stack else j % 3) * 42)) < 1e-8


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("controls", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--stack", action="store_true", help="carry a reserved answer slot to the final page")
    parser.add_argument("--macos-time", action="store_true", help="include /usr/bin/time -lp process peaks in bytes")
    parser.add_argument("--heap", action="store_true", help="use chain_heap to measure one native composition")
    parser.add_argument("--full", action="store_true", help="101 timed passes per case instead of two")
    parser.add_argument("--compare", type=Path, help="earlier run whose layout must match exactly")
    parser.add_argument("--pages", nargs="+", type=int, default=[100, 500, 1000, 5000])
    args = parser.parse_args()
    if args.heap and args.stack:
        parser.error("chain_heap uses the multicolumn control")
    base = controls(args.controls, args.stack)
    old = {}
    if args.compare:
        old = {(r["size"], r["kind"]): r for r in map(json.loads, traces(args.compare))}
    cmd = [args.binary.resolve()]
    if args.heap and args.full:
        parser.error("--heap accepts only one composition per process")
    if args.macos_time:
        cmd = ["/usr/bin/time", "-lp", *cmd]
    if not args.heap:
        cmd.append("--jumps")
    if not args.full and not args.heap:
        cmd.append("--smoke")
    for n in args.pages:
        for kind in ["paragraphs", "lines"]:
            request = story(base, n, kind, args.stack)
            raw = json.dumps(request, separators=(",", ":")).encode() + b"\n"
            output = subprocess.run(cmd, input=raw, stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE if args.macos_time else None, env={"PATH": ""})
            if output.returncode and output.stderr:
                raise RuntimeError(output.stderr.decode(errors="replace"))
            output.check_returncode()
            row = json.loads(output.stdout)
            peaks = {}
            if args.macos_time:
                for key, label in [("maxRSS", "maximum resident set size"), ("peakFootprint", "peak memory footprint")]:
                    found = re.findall(r"(\d+) +" + label, output.stderr.decode())
                    assert len(found) == 1, (key, found)
                    peaks[key] = int(found[0])
            if args.heap:
                assert row["pages"] == n and row["lines"] == n * 6
                assert row["peak"] >= row["held"] > 0
                if args.compare:
                    assert old[n, kind]["input"] == digest(raw)
                print(json.dumps(dict(size=n, kind=kind, input=digest(raw), **row, **peaks), separators=(",", ":")), flush=True)
                continue
            layout = row.pop("layout")
            validate(layout, request["markdown"], n, args.stack)
            fingerprint = digest(json.dumps(layout, separators=(",", ":"), sort_keys=True).encode())
            result = dict(size=n, kind=kind, input=digest(raw), layout=fingerprint)
            if args.compare:
                expected = old[n, kind]
                for field in ("input", "layout"):
                    assert result[field] == expected[field], (n, kind, field)
            for key in ["times", "allocations", "bytes"]:
                result[key] = row[key]["compose"]
                assert len(result[key]) == (101 if args.full else 2)
            print(json.dumps(dict(result, **peaks), separators=(",", ":")), flush=True)


if __name__ == "__main__":
    main()
