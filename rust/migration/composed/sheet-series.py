"""Time the middle frame of a 100 to 5,000 page textbook, in separate processes."""
from argparse import ArgumentParser
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from verify import verify, traces


def run(binary, request, size, smoke):
    flags = ["--smoke"] if smoke else []
    # The Rust process has no search path and sends only a ready signal and
    # aggregate measurements. The harness samples RSS once before the edits.
    with subprocess.Popen([binary, "--series", str(size), "--resident", *flags],
                          env={"PATH": ""}, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        proc.stdin.write(request + b"\n")
        proc.stdin.flush()
        if proc.stdout.readline() != b"@resident\n":
            raise RuntimeError(f"open failed for {size} pages")
        kib = int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(proc.pid)]))
        proc.stdin.write(b"ok\n")
        proc.stdin.flush()
        raw = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"probe failed for {size} pages ({proc.returncode})")
    result = json.loads(raw)
    result["residentAfterLayout"] = kib * 1024
    result["peakIncludingVerification"] = int(usage.ru_maxrss) * (1 if sys.platform == "darwin" else 1024)
    result["requestSHA256"] = hashlib.sha256(request).hexdigest()
    result["binarySize"] = binary.stat().st_size
    return result


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--labelled", action="store_true", help="put a label on the first picture of each page")
    parser.add_argument("--sizes", nargs="+", type=int, default=[100, 500, 1000, 5000])
    args = parser.parse_args()
    verify(args.out, args.out.name)
    source = next(line for line in traces(args.out / "inputs.ndjson") if json.loads(line)["key"] == "school-es")
    if args.labelled:
        request = json.loads(source)
        request["resources"][0]["anchors"] = [{"id": "coins", "x": 0.5, "y": 0.5}]
        plain = '::resource{id="foto-dinero" slot="dinero-fotos"}'
        assert request["markdown"].count(plain) == 1
        request["markdown"] = request["markdown"].replace(
            plain, ':::figure{resource="foto-dinero" slot="dinero-fotos"}\n::label[Monedas]{at="coins"}\n:::')
        source = json.dumps(request).encode()
    with args.dest.open("x") as file:
        for size in args.sizes:
            row = run(args.binary, source, size, args.smoke)
            assert row["pages"] == size
            for case in row["edits"]:
                assert len(case["work"]) == (3 if args.smoke else 101)
                assert all(w[-2:] == [1, size-1] for w in case["work"])
                ranks = [1] if args.smoke else [50, 95, 99]
                print(size, case["case"], *[sorted(case["timings"])[i] for i in ranks],
                      "ms", case["work"][:2], row["residentAfterLayout"], flush=True)
            print(json.dumps(row, separators=(",", ":")), file=file, flush=True)


if __name__ == "__main__":
    main()
