"""Time a fresh CLI process and check cache independence on a plain document."""

import argparse
import hashlib
import math
import shutil
import subprocess
import tempfile
import time
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--baseline", type=Path, help="Older CLI to time with the same caches")
    parser.add_argument("--cached", type=Path, help="Copy a cache with extra faces for both CLIs")
    parser.add_argument("--online", action="store_true", help="Also test the normal download policy")
    parser.add_argument("--runs", type=int, default=51)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")

    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / "book.md").write_bytes(b"# A short proof\n\nText with *emphasis* and **weight**.\n")
        if args.cached:
            shutil.copytree(args.cached, root / "cached")
        jobs = []
        for version, cli in (("current", args.cli), ("previous", args.baseline)):
            if cli:
                jobs.append((version, cli.resolve(), "empty"))
                if args.cached:
                    jobs.append((version, cli.resolve(), "cached"))
        if args.online:
            jobs.append(("current", args.cli.resolve(), "fresh"))

        times = {job: [] for job in jobs}
        hashes = {job: set() for job in jobs}
        for sample in range(args.runs + 1):
            for job in jobs if sample % 2 else reversed(jobs):
                version, cli, cache = job
                cmd = [cli, "pdf", "book.md", "--cache-dir", cache, "-o", "proof.pdf"]
                if cache == "empty" or not args.online:
                    cmd.append("--offline")
                start = time.perf_counter_ns()
                result = subprocess.run(cmd, cwd=root, capture_output=True)
                elapsed = (time.perf_counter_ns() - start) / 1e6
                if result.returncode:
                    raise SystemExit(result.stderr.decode(errors="replace"))
                if b"downloading" in result.stderr or (root / "fresh").exists():
                    raise SystemExit(f"Unexpected font lookup in {version} with {cache} cache")
                output = root / "proof.pdf"
                hashes[job].add(hashlib.sha256(output.read_bytes()).hexdigest())
                output.unlink()
                if sample:
                    times[job].append(elapsed)

        current = set()
        print("version cache runs p50_ms p95_ms p99_ms sha256")
        for job, values in times.items():
            version, _, cache = job
            values.sort()
            stats = [values[math.ceil(args.runs * p / 100) - 1] for p in (50, 95, 99)]
            print(version, cache, args.runs, *(f"{v:.2f}" for v in stats), *sorted(hashes[job]))
            if version == "current":
                current.update(hashes[job])
        if len(current) != 1:
            raise SystemExit("The current PDF varies with unrelated fonts or across runs")


if __name__ == "__main__":
    main()
