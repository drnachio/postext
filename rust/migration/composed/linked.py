"""Check long one-chapter jumps, commit and a last-frame lookup."""
from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
from verify import BASE, digest, traces


def report(rows, sizes, smoke):
    records = [(n,dense) for n in sizes for dense in (False,True)]
    for row,(n,dense) in zip(rows,records,strict=True):
        assert (n,dense) == (row["pages"],row["dense"])
        assert row["links"] == (n-1 if dense else 1)
        full = row["times"]["compose"][0]
        assert 0 < row["first"] <= row["last"] <= full
        print(n,"dense" if dense else "sparse", "first, full, requests, bytes", round(row["first"],4),
              round(full,4),row["allocations"]["compose"][0],row["bytes"]["compose"][0])
        for method,samples in row["reads"].items():
            ms=sorted(samples)
            assert len(ms) == (3 if smoke else 101)
            alloc = [sorted(row[k][method])[len(ms)//2] for k in ("requests","requested")]
            if method == "index":
                assert not any(row["requests"][method]) and not any(row["requested"][method])
            print(n,method,*(ms[i] for i in ([1] if smoke else [50,95,99])), "requests, bytes", *alloc,flush=True)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out",type=Path)
    parser.add_argument("binary",type=Path)
    parser.add_argument("dest",type=Path)
    parser.add_argument("--read",action="store_true")
    parser.add_argument("--smoke",action="store_true")
    parser.add_argument("--sizes",type=int,nargs="+",default=[100,500,1000,5000])
    args=parser.parse_args()
    for row in (BASE / "jumps.sha256").read_text().splitlines():
        sha,name=row.split()
        assert sha == digest((args.out / name).read_bytes()), name
    source=next(line for line in traces(args.out/"inputs.ndjson") if json.loads(line)["key"]=="attribute")
    if not args.read:
        with args.dest.open("x") as dest:
            for n in args.sizes:
                assert 3<=n<=5000
                for dense in (False,True):
                    flags=["--dense"] if dense else []
                    if args.smoke:
                        flags.append("--smoke")
                    raw=subprocess.check_output([args.binary,"--series",str(n),"--linked",*flags],
                                                env={"PATH":""},input=source+b"\n")
                    row=json.loads(raw)
                    row["requestSHA256"]=digest(source)
                    print(json.dumps(row,separators=(",",":")),file=dest,flush=True)
    records=[json.loads(line)for line in traces(args.dest)]
    assert all(r["requestSHA256"]==digest(source)for r in records)
    report(records,args.sizes,args.smoke)


if __name__=="__main__":
    main()
