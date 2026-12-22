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


COMBINED = "794b0dc54a95340880a3cf169f7bdfdc346a5d7476e5ddf3f1cbe1e43fd143c9"


def inspect(path, row, media, *, native_host, combined=False):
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
        asset = "Links/postext-vector-1.svg" if combined else "Links/lamp.png"
        check(image.find("Link").get("LinkResourceURI") == "file:" + asset, path, "URI")
        expected = COMBINED if combined else media
        if embedded:
            data = b64decode(image.findtext("Properties/Contents"))
            check(digest(data) == expected, path, "encoded picture")
            check(row["links"] == ([] if native_host else [[asset, expected]]), path, "embedded inventory")
        else:
            check(row["links"] == [[asset, expected]], path, row["links"])
            if combined:
                data = (path.parent / "combined.svg").read_bytes()
                check(digest(data) == expected, path, "combined link")
        if combined:
            vector = ET.fromstring(data)
            lamp, = vector.findall("{*}image")
            uri = lamp.get("{http://www.w3.org/1999/xlink}href")
            check(uri.startswith("data:image/png;base64,") and digest(b64decode(uri.split(",")[1])) == media,
                  path, "lamp in SVG")
            check([lamp.get(k) for k in ("x", "y", "width", "height")] == ["-18", "-43.2", "180", "216"],
                  path, "SVG crop")
            check(len(vector.findall("{*}rect")) > 200, path, "QR artwork")
    return alternative, [frame.get("ItemTransform"), image.get("ItemTransform") if image is not None else None], \
        digest(json.dumps(members).encode())


def evidence():
    here = Path(__file__).resolve().parent
    prior = json.loads((here.parent / "results/idml-alternatives-retained.json").read_text())["hosts"]
    for folder, host in [("original", "native"), ("rust", "rust-native")]:
        for key in ["named-embed", "named-link", "poster-embed", "poster-link"]:
            path = here / "evidence" / folder / (key + ".idml")
            check(digest(path.read_bytes()) == prior[host]["cases"][key]["sha256"], path, "archive changed")


    # A running image and a trim plate follow distinct size calculations.
    # Pin the restoration separately so the live --before comparison still
    # requires every field and digest, including all unrounded VDT crops.
    placed = json.loads((here.parent / "results/idml-alternatives-placed.json").read_text())["hosts"]
    restored = json.loads((here.parent / "results/idml-alternatives-preserved.json").read_text())["hosts"]
    check(prior.keys() == placed.keys() == restored.keys(), "plate hosts")
    for host, group in placed.items():
        current = restored[host]["cases"]
        check(current.keys() == group["cases"].keys(), host, "plate coverage")
        for key, before in group["cases"].items():
            expected = {k: v for k, v in before.items() if k != "ms"}
            if host in ("rust-wasm", "rust-native") and key in ("edge-embed", "edge-link"):
                original = prior[host]["cases"][key]
                check(original["input"] == before["input"] and original["view"] != before["view"],
                      host, key, "negative crop control")
                expected["view"] = original["view"]
            check(expected == {k: v for k, v in current[key].items() if k != "ms"}, host, key, "plate recovery")


def main(args):
    evidence()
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
        combined_keys = {"poster-embed", "poster-link"} if args.combined_poster and host.startswith("rust-") else set()
        vector = [["postext-vector-1.svg", "", str((root / "poster-link/combined.svg").resolve())]]
        requests = [dict(key=r["name"], path=str((root/r["name"]/"book.idml").resolve()), policy={"layout": "pages"},
                         links=(vector if r["name"] in combined_keys else links) if r["images"] == "link" else [])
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
            combined = key in combined_keys
            alt, placement, parts = inspect(path, r, media, native_host=host.startswith("rust-"), combined=combined)
            expected = r["alt"] if not r["decorative"] and (r["alt"] or "").strip() not in ("", "$ID/") else None
            expected_name = None if r["alt"] == "$ID/" else r["alt"] or "lamp.png"
            check(r["parsed"] == [[expected_name, alt]], host, key, "1.x reading", r["parsed"], alt)
            book = books[key]
            check("error" not in book, host, key, book.get("error"))
            values = [q.get("altText") for q in book["resources"]]
            check(values == r["descriptions"] == ([] if missing else [alt]), host, key, values, r["descriptions"], alt)
            check(r["original"] == (["image.missing"] if missing else ["image.svg"] if combined else []), host, key, r["original"])
            if not missing:
                check(not book["missingLinks"], host, key, book["missingLinks"])
                name = book["resources"][0]["svg" if combined else "bitmap"]["fileId"]
                check(digest(b64decode(dict(book["files"])[name])) == (COMBINED if combined else media), host, key, name)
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
    if args.combined_poster:
        check(frames == ["poster-embed", "poster-link"], frames, "negative control")
    if args.require_placement:
        check(not frames, frames, "frame or picture transform")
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
    p.add_argument("--combined-poster", action="store_true", help="reproduce only the interim SVG defect in #2600")
    p.add_argument("--require-placement", action="store_true")
    p.add_argument("--output", type=Path)
    main(p.parse_args())
