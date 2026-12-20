"""Counterbalanced short processes for the same two independent binaries."""
from argparse import ArgumentParser
import json
import math
from pathlib import Path
import subprocess
from verify import digest, traces, verify


def summarize(rows, n):
    pairs = {}
    for name in ("before", "after"):
        group = [r for r in rows if r["pages"] == n and r["revision"] == name]
        assert len(group) == 34 and [r["pair"] for r in group] == list(range(34))
        pairs[name] = group
        for key in ["parse", "first", "tenth", "middle", "last", "compose", "allocations", "bytes"]:
            values = []
            for row in group:
                if key == "compose":
                    values += row["timings"][key]
                elif key in ("bytes", "allocations"):
                    values += row[key]["compose"]
                else:
                    values += [event[key] for event in row["events"]]
            assert len(values) == 102
            values.sort()
            print(n, name, key, *(values[math.ceil(q*len(values))-1] for q in [.50,.95,.99]), flush=True)
    for key in ["first", "compose"]:
        # Compare adjacent processes, giving each pair one vote even on
        # a shared machine with occasional sustained background activity.
        def middle(row):
            samples = row["timings"][key] if key == "compose" else [e[key] for e in row["events"]]
            return sorted(samples)[1]

        changes = sorted(100*(middle(b)/middle(a)-1) for a,b in zip(pairs["before"], pairs["after"], strict=True))
        print(n, "paired percent change", key, *(changes[math.ceil(q*len(changes))-1] for q in [.25,.50,.75]))


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("dest", type=Path)
    parser.add_argument("--read", action="store_true")
    parser.add_argument("--sizes", nargs="+", type=int, default=[100, 500])
    args = parser.parse_args()
    verify(args.out, args.out.name)
    source = next(line for line in traces(args.out / "inputs.ndjson") if json.loads(line)["key"] == "school-es")
    request = digest(source)
    if not args.read:
        binaries = [("before",args.before),("after",args.after)]
        with args.dest.open("x") as file:
            for n in args.sizes:
                assert 20 <= n <= 5000
                for index in range(34):
                    for name, binary in binaries[::(-1 if index % 2 else 1)]:
                        raw = subprocess.check_output([binary,"--series",str(n),"--progress","--smoke"],
                                                      input=source+b"\n",env={"PATH":""})
                        row=json.loads(raw)
                        row.update(pair=index,revision=name,requestSHA256=request,binarySize=binary.stat().st_size)
                        print(json.dumps(row,separators=(",",":")),file=file,flush=True)
    records = [json.loads(v) for v in traces(args.dest)]
    assert len(records) == 68*len(args.sizes)
    for i, row in enumerate(records):
        assert row["requestSHA256"] == request
        assert row["revision"] == ("before" if i%4 in (0,3) else "after")
        assert row["pages"] == args.sizes[i//68] and row["pair"] == (i%68)//2
        assert len(row["events"]) == 3
        for e, total in zip(row["events"], row["timings"]["compose"], strict=True):
            assert e["unbounded"] == (row["pages"] if row["revision"] == "after" else 0)
            assert 0 < e["parse"] <= e["measure"] <= e["first"] <= e["tenth"] <= e["middle"] <= e["last"] <= total
    for n in args.sizes:
        summarize(records,n)


if __name__ == "__main__":
    main()
