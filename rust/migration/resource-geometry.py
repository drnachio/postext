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
    count = 0

    def warn(kind, a=None, b=None):
        different.add(story)
        mismatches.append([story, target, kind, a, b])

    for story in sorted(host.keys() | rust.keys()):
        target = None
        if story not in host or story not in rust:
            warn("story", story in host, story in rust)
            continue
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
    print(json.dumps(dict(stories=len(host), lines=count, differentStories=len(different),
                          differences=len(mismatches))))
    for row in mismatches:
        print(json.dumps(row, ensure_ascii=False))
    if not count or mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main(*sys.argv[1:])
