"""Verify PNG identity, curves, QR runs, timing and first-class IDML reads."""
import argparse
from base64 import b64decode
from collections import Counter
import json
from pathlib import Path
from statistics import median
import sys
from zipfile import ZipFile

from indents import unchanged_parts
from alternatives import check, digest as sha, native

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "composed"))
from anchor_checks import read, digest, percentiles
from poster_xml import inspect
from video_bounds import fixed, records


def verify_reader(reader, directory, files, poster):
    requests = [dict(key=k, path=str(p.resolve()), policy={"layout": "pages"}, links=[]) for k, p in files.items()]
    for key, book in native(reader, directory, requests).items():
        check("error" not in book, key, book.get("error"))
        check(not book["missingLinks"], key, book["missingLinks"])
        resource, = book["resources"]
        check((resource["kind"], resource["altText"]) == ("bitmap", "Velero"), key)
        name = resource["bitmap"]["fileId"]
        check(b64decode(dict(book["files"])[name]) == poster, key, "book image")


def capture(path, original, w, lamp):
    data = path.read_bytes()
    with ZipFile(path) as archive:
        check(archive.testzip() is None, path)
        parts = {k: archive.read(k) for k in archive.namelist()}
    runs = inspect(parts, w, lamp, original=original)
    return dict(sha256=sha(data), archive=len(data), runs=runs,
                spreads=sum(len(v) for k, v in parts.items() if k.startswith("Spreads/")))


def host_capture(directory, host, cases):
    folder = directory / host
    data = json.loads((folder/"results.json").read_text())
    check(data["host"] == host and [r["key"] for r in data["results"]] == list(cases), host)
    return {row["key"]: row for row in data["results"]}


def main(args):
    inputs, orig, other, direct = map(read, [args.inputs, args.wasm, args.node, args.measurements])
    check(inputs.keys() == orig.keys() == other.keys() == direct.keys() and len(inputs) == 28, "controls")
    lamp = (here.parents[2] / "packages/postext-idml/corpus/pictures/lamp.png").read_bytes()
    hosts = {"wasm": args.original, "native": args.original, "rust-wasm": args.sessions, "rust-native": args.sessions}
    hosts = {h: d for h, d in hosts.items() if d}
    captures = {h: host_capture(d, h, inputs) for h, d in hosts.items()}
    for root in (args.original/"native", args.directory):
        files = {k: root/k/"idml/book" if root == args.directory else root/(k+".idml") for k in inputs}
        verify_reader(args.reader, root, files, lamp)
    previous = json.loads(args.before.read_text())["cases"] if args.before else None
    check(not args.previous or previous, "use --previous with --before")
    if previous:
        check(list(previous) == list(inputs), "previous coverage")
    counts, cases = Counter(), {}
    for key, row in inputs.items():
        w, n, r = orig[key], other[key], direct[key]
        observations = {k: v for k, v in w.items() if k not in ("ms", "host")}
        check(all(n[k] == v for k, v in observations.items()), key, "original hosts")
        for field in ("video", "runs", "triangle"):
            check(fixed(r["control"][field]) == fixed(w[field]), key, field)
        check(fixed(list(records(w["items"]))) == fixed(list(records(r["control"]["items"]))), key, "paint")
        regular = capture(args.original/"native"/(key+".idml"), True, w, lamp)
        result = capture(args.directory/key/"idml/book", False, w, lamp)
        export, = r["exports"]
        warnings = ["idml.font.restricted"] * 2
        check(export["format"] == "idml" and export["reads"] == ["preset.json", "one.md", "lamp.png"], key)
        check(export["result"] == dict(bytes=result["archive"], issues=warnings, files=0), key, export["result"])
        proof = dict(request=digest(row), drawing=digest(observations), original=regular, rust=result)
        if args.previous:
            old = previous[key]["proof"]
            start, end = [d/key/"idml/book" for d in (args.previous, args.directory)]
            unchanged_parts(start, end, old["rust"]["sha256"], ("119.338", "124.255"))
            check(capture(start, False, w, lamp) == old["rust"], key, "old drawing")
            check(dict(proof, rust=old["rust"]) == old, key, "source or geometry changed")
        elif previous:
            check(proof == previous[key]["proof"], key, "archive, source or geometry changed")
        times = {}
        for host, directory in hosts.items():
            prior = not host.startswith("rust-")
            ruler = regular if prior else result
            record = captures[host][key]
            check(record["warnings"] == ([] if prior else warnings), key, host, record["warnings"])
            check(record["sha256"] == sha((directory/host/(key+".idml")).read_bytes()) == ruler["sha256"]
                  and record["bytes"] == ruler["archive"], key, host, "archive")
            times[host] = percentiles(record["ms"])
        cases[key] = dict(proof=proof, ms=times, direct={k: percentiles(export[k]) for k in ("ms", "requests", "bytes")})
        counts.update(dict(runs=result["runs"], frames=1, books=2, links=int(bool(w["video"].get("linkPoster")))))
    check(counts == dict(frames=28, runs=14966, books=56, links=24), counts)
    check(orig["size-40"]["video"]["qr"]["size"] == 177, "largest symbol")
    print(counts)
    for h in hosts:
        print(h, [median(r["ms"][h][i] for r in cases.values()) for i in range(3)])
    summary = {k: [median(r["direct"][k][i] for r in cases.values()) for i in range(3)] for k in cases["plain"]["direct"]}
    print("direct", summary)
    print("size-40", cases["size-40"]["direct"])
    if args.output:
        check(args.sessions is not None, "both retained binary captures required for publication")
        with args.output.open("x") as f:
            print(json.dumps(dict(samples=101, percentiles=[50, 95, 99], counts=counts, cases=cases),
                             allow_nan=False, separators=(",", ":")), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("inputs", "wasm", "node", "original", "directory", "measurements", "reader"):
        p.add_argument(name, type=Path)
    p.add_argument("--sessions", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--previous", type=Path, help="verify the exact #2634 changes to --before archives")
    p.add_argument("--output", type=Path)
    main(p.parse_args())
