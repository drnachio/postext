"""Time independent composition and an edit in a retained linked story.

A publication stops after 16 continuations by default. Extended cases
explicitly choose a longer flow. Validate every turn and both snapshots
in the Rust child. Release measurements include cumulative allocations
and the peak RSS for the complete process, including verification.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


def run(program, count, same, extended, receiver):
    command = [program.resolve(), str(count), "--edit"]
    if receiver:
        command.append("--receiver")
    if same:
        command.append("--same")
    if extended:
        command.append("--extended")
    with subprocess.Popen(command, stdout=subprocess.PIPE, env={"PATH": ""}) as proc:
        out = proc.stdout.read()
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError(f"Child failed for {command}")
    row = json.loads(out)
    expected = count if extended else min(count, 17)
    if row.get("receiver", False) != receiver:
        raise ValueError(f"Unexpected edit position {row}")
    if row["pages"] != expected or row["lines"] != count * 4 or row["edit"]["damage"] != 1:
        raise ValueError(f"Unexpected result {row}")
    row["peakRSS"] = int(usage.ru_maxrss) * (1 if sys.platform == "darwin" else 1024)
    return row


def summary(samples):
    ordered = sorted(samples)
    if len(ordered) == 101:
        return "/".join(f"{ordered[n]:.4f}" for n in (50, 95, 99))
    return f"{ordered[len(samples) // 2]:.4f}"


def report(rows):
    for r in rows:
        print(r["requested"], "same" if r["same"] else "narrow", "long" if r["extended"] else "default",
              r["pages"], len(r["peakRSS"]), r["compose"]["measured"], summary(r["compose"]["ms"]),
              r["edit"]["measured"], summary(r["edit"]["ms"]), r["edit"]["allocatedBytes"],
              max(r["peakRSS"]), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=Path("target/release/examples/linked_cost"))
    parser.add_argument("--receiver", action="store_true", help="edit a row placed in the second frame")
    parser.add_argument("--full", action="store_true", help="use 101 runs even for the longest inputs")
    parser.add_argument("--report", action="store_true", help="read existing measurements only")
    opt = parser.parse_args()
    if opt.report:
        report(map(json.loads, opt.out.read_text().splitlines()))
        return
    cases = [(20, False, False, 101)]
    for count, n in [(100, 101), (500, 7), (1000, 5), (5000, 1)]:
        cases.extend([(count, True, True, n), (count, False, True, n)])
    with opt.out.open("x", encoding="utf-8") as file:
        for count, same, extended, repeat in cases:
            traces, mem, reference = {"compose": [], "edit": []}, [], None
            for _ in range(101 if opt.full else repeat):
                sample = run(opt.program, count, same, extended, opt.receiver)
                mem.append(sample.pop("peakRSS"))
                for stage in traces:
                    traces[stage].append(sample[stage].pop("ms"))
                if reference is not None and sample != reference:
                    raise ValueError(f"Metrics changed within a group\n{sample}\n{reference}")
                reference = sample
            reference["peakRSS"] = mem
            for stage, values in traces.items():
                reference[stage]["ms"] = values
            print(json.dumps(reference, separators=(",", ":"), allow_nan=False), file=file, flush=True)
            report([reference])


if __name__ == "__main__":
    main()
