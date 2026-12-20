"""Compare public resource lines with the Rust VDT. Always report every gap."""
from collections import defaultdict
import json
from pathlib import Path
import sys


def cases(path):
    out = {}
    for line in Path(path).read_text().splitlines():
        case = json.loads(line)
        key = case["id"]
        if key in out:
            raise ValueError(f"duplicate story {key}")
        out[key] = case
    if not out:
        raise ValueError("empty result")
    return out


def rows(record):
    grouped = defaultdict(list)
    if "items" in record:
        for resource in record["items"]:
            for field in resource["fields"]:
                for line in field["lines"]:
                    grouped[resource["id"], field["name"]].append(
                        dict(line, page=resource["page"], value=field["value"]))
    else:
        for line in record["fields"]:
            grouped[line["id"], line["field"]].append(line)
    return {(key, field, i): row for (key, field), group in grouped.items()
            for i, row in enumerate(group)}


def main(left, right):
    host, rust = cases(left), cases(right)
    different, mismatches = set(), []
    count = field_hits = generated_hits = stops = 0

    def warn(kind, a=None, b=None):
        different.add(story)
        mismatches.append([story, target, kind, a, b])

    for story in sorted(host.keys() | rust.keys()):
        target = None
        if story not in host or story not in rust:
            warn("story", story in host, story in rust)
            continue
        if "layout" in host[story]:
            wanted, got = host[story]["layout"], rust[story]["layout"]
            for key in ("pages", "body", "warnings"):
                if wanted[key] != got[key]:
                    warn(key, wanted[key], got[key])
            frames = [dict(id=r["id"], page=r["page"], body=r["frame"]["body"], ordinal=r["ordinal"]) for r in host[story]["items"]]
            if frames != rust[story]["frames"]:
                warn("frames", frames, rust[story]["frames"])
        a, b = rows(host[story]), rows(rust[story])
        for target in sorted(a.keys() | b.keys()):
            if target not in a or target not in b:
                warn("line", target in a, target in b)
                continue
            count += 1
            u, v = a[target], b[target]
            for key in ("text", "page", "bounds", "baseline", "chapterCaret"):
                if u[key] != v[key]:
                    warn(key, u[key], v[key])
            if not v["ownerHit"] or u["hit"] is None:
                warn("center", u["hit"], v["ownerHit"])
            if "stops" in v:
                raw = u["value"].encode("utf-8")
                if u.get("generated"):
                    # 1.x segment metadata owns this decision. A label
                    # must remain hittable without becoming editable.
                    generated_hits += 1
                    if v["fieldCaret"] is not None:
                        warn("generatedFieldCaret", None, v["fieldCaret"])
                    if u["hit"] == u["text"] and (v["stops"] or v["authored"] is not None):
                        warn("generatedSource", None, v["authored"])
                elif v["fieldCaret"] in v["stops"]:
                    field_hits += 1
                else:
                    warn("fieldCaret", u["hit"], v["fieldCaret"])
                for byte, unit in v["stops"]:
                    stops += 1
                    if not 0 <= byte <= len(raw):
                        warn("raw offset", len(raw), byte)
                        continue
                    prefix = raw[:byte].decode("utf-8")
                    actual = len(prefix.encode("utf-16-le")) // 2
                    if unit != actual:
                        warn("unit", actual, unit)
                if v["stops"]:
                    offsets = [i for i, _ in v["stops"]]
                    measured = [min(offsets), max(offsets)]
                    if v["authored"] != measured:
                        warn("source", measured, v["authored"])
    print(json.dumps(dict(stories=len(host), lines=count, differentStories=len(different),
                          fieldHits=field_hits, generatedHits=generated_hits, stops=stops, differences=len(mismatches))))
    for row in mismatches:
        print(json.dumps(row, ensure_ascii=False))
    if not count or mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main(*sys.argv[1:])
