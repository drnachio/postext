"""Check inner resource geometry distinct from logical placeholder lines."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import subprocess
from compare import difference
from verify import BASE, digest, select_cases, traces, verify


def occurrences(seq, key):
    # The same resource may appear on several pages or in multiple frames.
    seen = Counter()
    for entry in seq:
        k = key(entry)
        seen[k] += 1
        yield (k, seen[k]), entry


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("objects", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--capture", type=Path)
    parser.add_argument("--read", action="store_true")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="append", default=[])
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--only", action="append", default=[], help="run one verified case key (repeatable)")
    derived = parser.add_mutually_exclusive_group()
    derived.add_argument("--catalog", action="store_true", help="check resource type completion and implicit labels")
    derived.add_argument("--labels", action="store_true", help="check the captions and notes separately from references")
    derived.add_argument("--tall", action="store_true", help="check the optional page limit and continuation")
    derived.add_argument("--peers", action="store_true", help="check the body, caption and note after group fitting")
    derived.add_argument("--pictures", action="store_true", help="check the picture fit ladder in authored frames")
    derived.add_argument("--axes", action="store_true", help="use mirrored and vertical frame controls")
    derived.add_argument("--figures", action="store_true", help="use figure controls derived from the verified host")
    args = parser.parse_args()
    if args.only and args.strict:
        parser.error("--strict always checks the complete corpus")
    verify(args.out, args.out.name)
    suite = next((name for name in ("catalog", "labels", "tall", "peers", "pictures", "figures", "axes") if getattr(args, name)), "objects")
    for pin in (BASE / (suite + ".sha256")).read_text().splitlines():
        checksum, name = pin.split()
        assert digest((args.objects / name).read_bytes()) == checksum, name
    name = "expected.ndjson" if suite == "objects" else "fields.ndjson"
    reference = list(map(json.loads, traces(args.objects / name)))
    entry = args.out if suite == "objects" else args.objects
    reference, source = select_cases(reference, entry / "inputs.ndjson", args.only)
    if args.read:
        data = args.binary.read_bytes()
    else:
        command = [args.binary, "--objects", "--aliases", Path(__file__).with_name("bound-families.json")]
        data = subprocess.check_output(command, input=source, env={"PATH": ""})
    if args.capture:
        with args.capture.open("xb") as file:
            file.write(data)
    failed = []
    matched = []
    groups = Counter()
    counts = Counter()

    def compare(field, where, a, b):
        groups[field] += 1
        diff = difference(a, b)
        if diff:
            failed.append([key, field, where, *diff])
            counts[field] += 1

    def pairs(field, path, a, b, by):
        left = dict(occurrences(a, by))
        right = dict(occurrences(b, by))
        compare(field + ".order", path, list(left), list(right))
        for (name, n) in dict.fromkeys([*left, *right]):
            loc = f"{path}/{name}/{n}"
            if (name, n) in left and (name, n) in right:
                yield loc, left[name, n], right[name, n]
            else:
                compare(field + ".present", loc, (name, n) in left, (name, n) in right)

    for ref, line in zip(reference, data.split(b"\n")[:-1], strict=True):
        row = json.loads(line)
        key = ref["key"]
        assert row["key"] == key
        start = len(failed)
        for loc, host, item in pairs("resource", "", ref["items"], row["items"], lambda e: e["id"]):
            for name in ("page", "frame", "body"):
                compare(name, loc, host[name], item[name])
            for kind, by in (("cells", lambda c: (c["row"], c["col"])), ("fields", lambda l: l["name"])):
                for path, a, b in pairs(kind, loc, host[kind], item[kind], by):
                    for field in sorted(a.keys() | b.keys()):
                        compare(kind + "." + field, path, a.get(field), b.get(field))
        if start == len(failed):
            matched.append(key)
    print(len(matched), "matching cases,", len(failed), "open comparisons")
    for field in sorted(groups):
        print(field, groups[field] - counts[field], "/", groups[field])
    if args.report:
        with args.report.open("x") as file:
            json.dump(dict(matched=matched, totals=groups, differences=failed), file)
    assert set(args.require) <= set(matched), set(args.require) - set(matched)
    if args.strict:
        assert not failed, failed[:2]


if __name__ == "__main__":
    main()
