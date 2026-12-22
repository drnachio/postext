"""Verify IDML alternate text at the XML, object model and book levels."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from xml.etree import ElementTree as ET
from zipfile import ZipFile


def check(ok, *info):
    if not ok:
        raise ValueError(info)


def digest(data):
    return sha256(data).hexdigest()


def native(program, root, requests):
    output = subprocess.run([str(program.resolve()), "book"], input="".join(json.dumps(q) + "\n" for q in requests),
                            env={"PATH": ""}, cwd=root, text=True, capture_output=True, check=True)
    records = dict(json.loads(line) for line in output.stdout.splitlines())
    check(list(records) == [r["key"] for r in requests], "book count")
    return records


def inspect(path, row, media):
    # Hash every expanded member after removing just the single custom
    # export element. Any change to a picture, path, style or index fails.
    members = []
    frames = []
    with ZipFile(path) as archive:
        for name in archive.namelist():
            data = archive.read(name)
            if name.startswith("Spreads/") and name.endswith(".xml"):
                tree = ET.fromstring(data)
                options = list(tree.iter("ObjectExportOption"))
                chosen = [f for f in tree.iter("Rectangle") if f.get("ContentType") == "GraphicType"]
                check(sum(len(f.findall("ObjectExportOption")) for f in chosen) == len(options), path, "owner")
                frames.extend(chosen)
                data, n = re.subn(rb"<ObjectExportOption [^<>]*/>", b"", data)
                check(n == len(options), path, name, n)
            members.append([name, digest(data)])
    frame, = frames
    check(frame.get("Name") == (row["alt"] or "lamp.png"), path, frame.attrib)
    image = frame.find("Image")
    check((image is None) == row["name"].startswith("missing-"), path, "image")
    children = list(frame)
    opts = frame.findall("ObjectExportOption")
    alternative = None
    if opts:
        opt, = opts
        check(opt.get("AltTextSourceType") == "SourceCustom", path, opt.attrib)
        alternative = opt.attrib["CustomAltText"]
        check(children.index(frame.find("Properties")) < children.index(opt), path, "properties order")
        if image is not None:
            check(children.index(opt) < children.index(image), path, "image order")
    if image is not None:
        embedded = row["images"] == "embed"
        check(image.find("Link").get("StoredState") == ("Embedded" if embedded else "Normal"), path, "link state")
        if embedded:
            check(digest(b64decode(image.findtext("Properties/Contents"))) == media, path, "encoded picture")
        else:
            check(row["links"] == [["Links/lamp.png", media]], path, row["links"])
    return alternative, [frame.get("ItemTransform"), image.get("ItemTransform") if image is not None else None], \
        digest(json.dumps(members).encode())


def main(args):
    result = {}
    prev = json.loads(args.before.read_text())["hosts"] if args.before else {}
    for host in ["wasm", "native", "rust-wasm", "rust-native"]:
        root = args.root / host
        raw = json.loads((root / "results.json").read_text())
        rows = raw["output"]
        check(raw["host"] == host and len(rows) == 28 and len({r["name"] for r in rows}) == 28, host)
        media = digest(Path("packages/postext-idml/corpus/pictures/lamp.png").read_bytes())
        check(raw["media"] == media, host, "input media")
        links = [["lamp.png", "", str(Path("packages/postext-idml/corpus/pictures/lamp.png").resolve())]]
        requests = [dict(key=r["name"], path=str((root/r["name"]/"book.idml").resolve()), policy={"layout": "pages"},
                         links=links if r["images"] == "link" else [])
                    for r in rows if not r.get("error")]
        books = native(args.reader, root, requests)
        counts, results = Counter(), {}
        for r in rows:
            key = r["name"]
            item = {f: r[f] for f in ("input", "view", "alt", "images", "decorative")}
            results[key] = item
            missing = key.startswith("missing-")
            if r.get("error"):
                check(host.startswith("rust-") and missing and r["error"] == "resource", host, key, r)
                item["error"] = r["error"]
                counts["resourceErrors"] += 1
                continue
            path = root/key/"book.idml"
            check(digest(path.read_bytes()) == r["sha256"], path, "archive digest")
            alt, placement, parts = inspect(path, r, media)
            expected = r["alt"] if not r["decorative"] and (r["alt"] or "").strip() not in ("", "$ID/") else None
            expected_name = None if r["alt"] == "$ID/" else r["alt"] or "lamp.png"
            check(r["parsed"] == [[expected_name, alt]], host, key, "1.x reading", r["parsed"], alt)
            book = books[key]
            check("error" not in book, host, key, book.get("error"))
            values = [q.get("altText") for q in book["resources"]]
            check(values == r["descriptions"] == ([] if missing else [alt]), host, key, values, r["descriptions"], alt)
            check(r["original"] == (["image.missing"] if missing else []), host, key, r["original"])
            if not missing:
                check(not book["missingLinks"], host, key, book["missingLinks"])
                name = book["resources"][0]["bitmap"]["fileId"]
                check(digest(b64decode(dict(book["files"])[name])) == media, host, key, name)
            times = sorted(r["ms"])
            check(len(times) == 101 or args.smoke, host, key, len(times))
            item.update(altText=alt, frame=placement, parts=parts, files=r["links"], sha256=r["sha256"],
                        expected=expected, warnings=r["original"], bytes=r["length"])
            if not args.smoke:
                item["ms"] = [times[i] for i in [50, 95, 99]]
            counts["packages"] += 1
            counts["explicit"] += int(expected is not None)
            counts["preserved"] += int(expected is not None and alt == expected)
            counts["books"] += int(not missing and expected is not None and values == [expected])
            counts["spurious"] += int(expected is None and alt is not None)
            if args.require:
                check(alt == expected, host, key, expected, alt)
        if args.before:
            old = prev[host]["cases"]
            check(list(old) == list(results), host, "controls")
            for key, row in results.items():
                if row.get("error"):
                    check(old[key] == row, host, key, "missing")
                    continue
                for field in ("input", "view", "parts", "frame", "files", "expected", "warnings"):
                    check(row[field] == old[key][field], host, key, field)
                if old[key]["expected"] == old[key]["altText"]:
                    check(row["sha256"] == old[key]["sha256"], host, key, "unchanged package")
        print(host, dict(counts))
        result[host] = dict(counts=counts, cases=results)
    for first, second in [("wasm", "native"), ("rust-wasm", "rust-native")]:
        for key, row in result[first]["cases"].items():
            check(all(v == result[second]["cases"][key][k] for k, v in row.items() if k != "ms"), first, key)
    frames = []
    for key, row in result["native"]["cases"].items():
        other = result["rust-native"]["cases"][key]
        check(other["input"] == row["input"], key)
        if not other.get("error") and other["frame"] != row["frame"]:
            frames.append(key)
    print("Different frame or picture transforms", frames)
    if args.output:
        check(not args.smoke, "smoke measurements cannot be published")
        with args.output.open("x") as f:
            print(json.dumps(dict(hosts=result, transforms=frames, samples=101, percentiles=[50, 95, 99]),
                             separators=(",", ":"), ensure_ascii=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("reader", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--require", action="store_true")
    p.add_argument("--smoke", action="store_true")
    p.add_argument("--output", type=Path)
    main(p.parse_args())
