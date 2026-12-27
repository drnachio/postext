#!/usr/bin/env python3
"""Time of each step of the composition of whole books, and of their PDF.

    python3 rust/migration/stage-costs.py OUT.ndjson [BOOK...] > table.md
    python3 rust/migration/stage-costs.py --read OUT.ndjson > table.md

Build the program first, from `rust`:

    cargo build --release -p postext-engine --all-features --example stage_cost

BOOK is the name of a public preset, the path of a project or `mixed:PAGES`.
Without books it takes three public ones and generated books of mixed content
of 100, 500, 1,000 and 5,000 pages. Each sample is a new process, and the
books take turns, so that a busy minute does not fall on one of them only.
OUT.ndjson must be a new file. It keeps every sample with the program, the
revision, the number of threads and the load of the machine.

  PROGRAM=path     the example (rust/target/release/examples/stage_cost)
  ROUNDS=101       processes for each book
  WARM=3           further compositions and exports in each process
  THREADS=0        0 takes the cores up to eight. With 1 the times are those
                   of the processor too
  COMMIT=name      revision of the program (that of the working tree)

The cold times are of the first composition of a process, and the warm ones of
the next compositions of the same session, which keeps what it measured. The
percentiles of the cold times have ROUNDS samples and those of the warm times
ROUNDS x WARM. With fewer than 100 samples p99 is the slowest one. MEMORY is
the largest resident size of the process, cold, warm and PDF together. The
requests to the allocator come from one more process, because counting them
takes time.
"""
import hashlib
import json
import math
import os
import pathlib
import platform
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
PROGRAM = pathlib.Path(os.environ.get("PROGRAM", ROOT / "rust/target/release/examples/stage_cost")).resolve()
PRESETS = ROOT / "apps/web/public/presets"
BOOKS = [*(str(PRESETS / name) for name in ("don-quijote", "openstax-fisica", "senales")),
         *(f"mixed:{pages}" for pages in (100, 500, 1000, 5000))]
ROUNDS, WARM, THREADS = (int(os.environ.get(name, n)) for name, n in (("ROUNDS", 101), ("WARM", 3), ("THREADS", 0)))
STEPS = ["read", "number", "measure", "place", "build", "finish"]


def sample(book, *options):
    child = subprocess.Popen([PROGRAM, book, "--warm", str(WARM), "--threads", str(THREADS), *options],
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    # Neither output fills a pipe: one line, or one error.
    out, error = child.stdout.read(), child.stderr.read()
    _, status, used = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise SystemExit(f"{book}: {error.strip()[-400:] or child.returncode}")
    row = json.loads(out)
    row["book"] = pathlib.Path(book).stem
    row["memory"] = used.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    row["cpu"] = (used.ru_utime + used.ru_stime) * 1e3
    return row


def percentile(values, share):
    """The nearest rank, which is always one of the samples."""
    values = sorted(values)
    return values[max(0, math.ceil(share * len(values)) - 1)]


def cell(values):
    return " / ".join(f"{percentile(values, p):,.{2 if max(values) < 100 else 0}f}" for p in (0.5, 0.95, 0.99))


def table(rows):
    books = list(dict.fromkeys(r["book"] for r in rows))
    kept = {b: [r for r in rows if r["book"] == b] for b in books}
    first = rows[0]
    print(f"Program {first['program']} of {first['commit']}, {first['machine']}, threads: {first['threads'] or 'the cores up to eight'}.")
    print(f"Load of the machine from {min(r['load'] for r in rows):.1f} to {max(r['load'] for r in rows):.1f}.")
    print("Times in milliseconds, p50 / p95 / p99.\n")
    print("| Book | Pages | Passes | Processes | Memory, MB | Requests, cold | Bytes asked, cold, MB | Heap, cold, MB |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for book, all_ in kept.items():
        timed = [r for r in all_ if not r["heap"]]
        heap = next((r["heap"]["cold"] for r in all_ if r["heap"]), None)
        asked = [f"{heap['requests']:,}", f"{heap['bytes'] / 1e6:,.0f}", f"{heap['peak'] / 1e6:,.0f}"] if heap else ["", "", ""]
        assert len({(r["pages"], r["pdfBytes"], r["cold"]["passes"]) for r in all_}) == 1, f"{book} has other pages in some runs"
        print(f"| {book} | {all_[0]['pages']:,} | {all_[0]['cold']['passes']} | {len(timed)} | "
              f"{max(r['memory'] for r in timed) / 1e6:,.0f} | {' | '.join(asked)} |")
    for title, pick in (("Cold", lambda r: [r["cold"]]), ("Warm", lambda r: r["warm"])):
        print(f"\n{title}\n\n| Book | First page | Whole book | {' | '.join(s.capitalize() for s in STEPS)} | PDF |")
        print("| --- |" + " ---: |" * (len(STEPS) + 3))
        for book, all_ in kept.items():
            timed = [r for r in all_ if not r["heap"]]
            runs = [c for r in timed for c in pick(r)]
            pdf = [ms for r in timed for ms in (r["pdf"][:1] if title == "Cold" else r["pdf"][1:])]
            if not runs:
                continue
            cells = [cell([c[key] for c in runs]) for key in ("firstPage", "total", *STEPS)]
            print(f"| {book} | {' | '.join(cells)} | {cell(pdf)} |")
    print("\n| Book | Fonts | Open | Session |\n| --- | ---: | ---: | ---: |")
    for book, all_ in kept.items():
        timed = [r for r in all_ if not r["heap"]]
        print(f"| {book} | {' | '.join(cell([r[key] for r in timed]) for key in ('fonts', 'open', 'session'))} |")


def main():
    args = sys.argv[1:]
    if args[:1] == ["--read"]:
        return table([json.loads(line) for line in open(args[1])])
    if not args:
        raise SystemExit(__doc__)
    out = pathlib.Path(args[0])
    books = [str(PRESETS / b) if (PRESETS / b).is_dir() else b for b in args[1:]] or BOOKS
    commit = os.environ.get("COMMIT") or subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, text=True).strip()
    same = {"program": hashlib.sha256(PROGRAM.read_bytes()).hexdigest()[:12], "commit": commit,
            "machine": f"{platform.system()} {platform.machine()}, {os.cpu_count()} cores", "threads": THREADS}
    rows = []
    with out.open("x") as file:
        for step in range(ROUNDS + 1):
            for book in books:
                row = sample(book, *(["--heap", "--check"] if step == 0 else [])) | same | {"load": round(os.getloadavg()[0], 1)}
                rows.append(row)
                file.write(json.dumps(row) + "\n")
                file.flush()
            print(f"{step} of {ROUNDS}", file=sys.stderr)
    table(rows)


main()
