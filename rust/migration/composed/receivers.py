"""Independent checks for rectangular receiver exclusions, issue 2514.

Run on the directory produced by bound.mjs. Read the original 1.x
projections from the checked-in streams, verified against the existing
hashes, so the two sides of the comparison survive a repair of both hosts.
"""
import json
from argparse import ArgumentParser
from pathlib import Path
import re
import zlib

from verify import BASE, digest, traces

RECEIVERS = {"b", "c"}
STORY = RECEIVERS | {"body", "rest"}
CONTACTS = {"threadwrap": (18, 42, 51), "splitwrap": (63, 207, 267)}


def lines(frame):
    return [line for block in frame["content"] for line in block["lines"]]


def intersects(l, rect, gap):
    for axis, dim in (("x", "width"), ("y", "height")):
        edge = max(l[axis], rect[axis] - gap)
        end = min(l[axis] + l[dim], rect[axis] + rect[dim] + gap)
        if end - edge <= .01:
            return False
    return True


def contacts(layout, config):
    gap = config["layout"]["wrap"]["gap"]["value"]
    templates = {t["id"]: t["frames"] for t in config["pageTemplates"]}
    hits = []
    for p, page in enumerate(layout["pages"]):
        frames = page["frames"]
        masks = {f["name"] for f in templates[page["template"]]
                 if f.get("exclude") == "push" and not f.get("rotate")}
        for mask in frames:
            rect = mask["rect"]
            if mask["name"] not in masks or rect["height"] <= 0:
                continue
            for frame in frames:
                if frame["name"] in RECEIVERS:
                    for i, line in enumerate(lines(frame)):
                        if intersects(line[3], rect, gap):
                            hits.append((p, frame["name"], i, mask["name"], intersects(line[3], rect, 0)))
    return hits


def original(name, expected):
    data = zlib.decompress((BASE / (name + "-receivers.zlib")).read_bytes())
    if digest(data) != expected:
        raise ValueError(f"{name} receiver archive differs from the original 1.x hash")
    return data.rstrip(b"\n").split(b"\n")


def check_text(row, doc):
    # The corpus has no automatic hyphens. Keep punctuation and order.
    # A detached initial is outside the lines of the first frame.
    src = doc["markdown"]
    start = src.index("A little")
    stop = src.index("\n:::", start)
    content = src[start:stop]
    text = re.sub(r"\(https://example\.org\)|[\[\]*]", "", content)
    if ":::paragraphs{style=first}" in src:
        text = text[1:] + src[stop+4:].split("\n::::")[0]
    story = [l for p in row["layout"]["pages"] for f in p["frames"]
             if f["name"] in STORY for l in lines(f)]
    words = lambda text: re.findall(r"\S+", text)
    if words(text) != [word for line in story for word in words(line[0])]:
        raise ValueError(f"{row['key']} lost, repeated or changed a word")
    if any(a[2] > b[1] for a, b in zip(story, story[1:])):
        raise ValueError(f"{row['key']} non-monotone source positions")


def compare(name, host, clean=False):
    pins = {f: h for h, f in (r.split() for r in (BASE / (name + ".sha256")).read_text().splitlines())}
    for path in ["inputs.ndjson", "aliases.json"]:
        if digest((host / path).read_bytes()) != pins[path]:
            raise ValueError(f"{name} changed {path}")
    before = original(name, pins["expected.ndjson"])
    old_cases, old_ink, old_gap, changed, hits = 0, 0, 0, [], {}
    for raw, prior, current in zip(traces(host / "inputs.ndjson"), before, traces(host / "expected.ndjson"), strict=True):
        doc, prev, now = map(json.loads, (raw, prior, current))
        k = doc["key"]
        if k != prev["key"] or k != now["key"]:
            raise ValueError("case identities changed")
        old = contacts(prev["layout"], doc["config"])
        old_cases += bool(old)
        old_ink += sum(t[-1] for t in old)
        old_gap += len(old)
        if old:
            check_text(prev, doc)
            check_text(now, doc)
        if prior != current:
            changed.append(k)
        new = contacts(now["layout"], doc["config"])
        if new:
            hits[k] = new
    counts = old_cases, old_ink, old_gap
    if counts != CONTACTS[name]:
        raise ValueError(f"unrecognized starting geometry {counts}")
    print(name, len(before), "stories,", counts, "original cases/boxes/with clearance,",
          len(changed), "changed,", len(hits), "still intersecting")
    if clean and hits:
        key = next(iter(hits))
        raise ValueError(f"{key} still intersects {hits[key]}")
    return hits, changed


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=CONTACTS)
    parser.add_argument("host", type=Path)
    parser.add_argument("--clean", action="store_true", help="reject overlapping lines or insufficient clearance")
    opt = parser.parse_args()
    compare(opt.suite, opt.host, opt.clean)
