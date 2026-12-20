"""Measure real provisional page delivery during composition, in milliseconds."""
from argparse import ArgumentParser
import hashlib
import json
from pathlib import Path
import subprocess
from verify import verify, traces


def report(result, size, smoke):
    assert result["pages"] == size
    events = result["events"]
    count = 3 if smoke else 101
    assert len(events) == count
    for marks, total in zip(events, result["timings"]["compose"], strict=True):
        assert 0 < marks["parse"] <= marks["measure"] <= marks["first"]
        assert marks["first"] <= marks["tenth"] <= marks["middle"] <= marks["last"] <= total
        assert marks["measure"] <= marks["paginate"] <= total
        assert 0 <= marks["unbounded"] <= size
    ranks = [1] if smoke else [50, 95, 99]
    for name in ["parse", "measure", "first", "tenth", "middle", "last", "paginate", "compose", "unbounded"]:
        values = sorted(result["timings"][name] if name == "compose" else [row[name] for row in events])
        print(size, name, *[values[i] for i in ranks], flush=True)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--read", action="store_true")
    parser.add_argument("--sizes", nargs="+", type=int, default=[100, 500, 1000, 5000])
    args = parser.parse_args()
    verify(args.out, args.out.name)
    source = next(line for line in traces(args.out / "inputs.ndjson") if json.loads(line)["key"] == "school-es")
    digest = hashlib.sha256(source).hexdigest()
    if args.read:
        for line, size in zip(traces(args.dest), args.sizes, strict=True):
            result = json.loads(line)
            assert result["requestSHA256"] == digest
            report(result, size, args.smoke)
        return
    with args.dest.open("x") as file:
        flags = ["--smoke"] if args.smoke else []
        for size in args.sizes:
            assert 20 <= size <= 5000
            raw = subprocess.check_output([args.binary, "--series", str(size), "--progress", *flags],
                                          input=source+b"\n", env={"PATH": ""})
            result = json.loads(raw)
            result["requestSHA256"] = digest
            result["binarySize"] = args.binary.stat().st_size
            report(result, size, args.smoke)
            print(json.dumps(result, separators=(",", ":")), file=file, flush=True)


if __name__ == "__main__":
    main()
