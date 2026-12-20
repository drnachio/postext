"""Check source, physical pages, note bands, separators and note text."""
from argparse import ArgumentParser
import json
from pathlib import Path
import subprocess
from verify import BASE, digest, traces


def compare(ref, rows):
    assert [r["key"] for r in rows] == [r["key"] for r in ref]
    failures = []
    for expected, result in zip(ref, rows, strict=True):
        key = result["key"]
        for field in ("pages", "areas", "blocks", "lines"):
            a, b = expected[field], result["notes"][field]
            if a != b:
                first = next((i for i in range(min(len(a),len(b))) if a[i] != b[i]),min(len(a),len(b)))
                failures.append(dict(key=key,field=field,first=first,reference=a,actual=b))
                print(key,field,first,str(a[first:first+1])[:139],str(b[first:first+1])[:139])
    print("Fully matched",len(rows)-len({f["key"] for f in failures}),"/",len(rows))
    return failures


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("results", type=Path)
    parser.add_argument("--read", action="store_true")
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    for line in (BASE / "notes.sha256").read_text().splitlines():
        sha,name = line.split()
        assert digest((args.out / name).read_bytes()) == sha, name
    reference = [json.loads(v) for v in traces(args.out / "expected.ndjson")]
    if not args.read:
        flags = ["--smoke"] if args.smoke else []
        faces = Path(__file__).with_name("bound-families.json")
        raw = subprocess.check_output([args.binary,"--notes","--aliases",faces,*flags],env={"PATH":""},
                                      input=(args.out / "inputs.ndjson").read_bytes())
        with args.results.open("xb") as file:
            file.write(raw)
    results = [json.loads(v) for v in traces(args.results)]
    for v in results:
        if v["times"]:
            for f in ("times","allocations","bytes"):
                assert len(v[f]["compose"]) == (2 if args.smoke else 101)
            ms = sorted(v["times"]["compose"])
            print(v["key"], *(ms[i] for i in ([0] if args.smoke else [50,95,99])), "ms")
    failed = compare(reference,results)
    if failed and args.strict:
        raise SystemExit(1)


if __name__=="__main__":
    main()
