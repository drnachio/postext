"""Compare exposed parser fields without changing the reference or rounding positions."""
import argparse
import collections
import itertools
import json
import sys

KEYS = ("type", "text", "sourceStart", "sourceEnd", "resourceId", "level", "tex",
        "listKind", "startNumber", "depth", "checked", "footnoteDef", "continuesParagraph",
        "directiveName", "containerName", "attrs", "containerAttrs", "directiveAttrs")


def runs(block):
    if "marks" in block:
        marks = block["marks"]
    else:
        marks = []
        end = 0
        for span in block.get("spans", []):
            start = end
            end += len(span["text"].encode("utf-16-le", "surrogatepass")) // 2
            decorations = [link for link in span.get("links", []) if link.get("underline") or link.get("strike")]
            cuts = {end, *(start + link[k] for link in decorations for k in ("start", "end"))}
            for cut in sorted(c for c in cuts if start < c <= end):
                marks.append([cut, bool(span.get("bold")), bool(span.get("italic")),
                              *(bool(span.get(k)) or any(link.get(k) and link["start"] < cut-start <= link["end"]
                                                         for link in decorations) for k in ("underline", "strike"))])
    merged = []
    for mark in marks:
        if merged and merged[-1][1:] == mark[1:]:
            merged.pop()
        merged.append(mark)
    return merged


def excerpt(x, y):
    if isinstance(x, (str, list)) and isinstance(y, type(x)):
        at = next((i for i, (a, b) in enumerate(zip(x, y)) if a != b), min(len(x), len(y)))
        start, stop = max(at - 25, 0), at + 50
        if isinstance(x, list):
            start, stop = max(at - 2, 0), at + 3
        return f"@{at} {x[start:stop]!r} -> {y[start:stop]!r}"
    return f"{repr(x)[:96]} -> {repr(y)[:96]}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference")
    parser.add_argument("native")
    parser.add_argument("--show", default="all")
    parser.add_argument("--limit", type=int, default=3)
    parser.add_argument("--cases", help="project-host JSONL to print source excerpts")
    parser.add_argument("--file", default="")
    parser.add_argument("--details", help="record every divergence as JSON lines")
    args = parser.parse_args()
    mismatches = collections.Counter()
    seen = collections.Counter()
    affected = set()
    totals = collections.Counter()
    detail = open(args.details, "w", encoding="utf-8") if args.details else None
    samples = collections.defaultdict(set)
    sources = (c["markdown"] for line in open(args.cases, encoding="utf-8")
               for c in json.loads(line)["chapters"]) if args.cases else None
    ref = open(args.reference, encoding="utf-8")
    new = open(args.native, encoding="utf-8")
    for number, (a, b) in enumerate(itertools.zip_longest(ref, new), 1):
        assert a and b, f"missing chapter at line {number}"
        a, b = json.loads(a), json.loads(b)
        src = next(sources) if sources else ""
        for key in ("file", "request", "chapter"):
            assert a[key] == b[key], (number, key, a[key], b[key])
        name = f"{a['file']} {a['request']} {a['chapter']}"
        if args.file not in name:
            continue
        totals["chapters"] += 1
        left, right = a["blocks"], b.get("blocks", [])
        totals["referenceBlocks"] += len(left)
        totals["nativeBlocks"] += len(right)
        def record(key, expect, actual, i=None):
            if expect == actual:
                return
            mismatches[key] += 1
            affected.add(number)
            if detail:
                print(json.dumps([number, i, name, key, excerpt(expect, actual)], ensure_ascii=False), file=detail)
            if args.show != "all" and key not in args.show.split(","):
                return
            if seen[key] >= args.limit:
                return
            text = ""
            if i is not None and i < len(left):
                block = left[i]
                if src:
                    pos = (a["contentOffset"] + block.get("sourceStart", 0))*2
                    text = src.encode("utf-16-le")[pos:pos+280].decode("utf-16-le", "ignore")
                else:
                    text = block.get("text", "")[:96]
            data = (excerpt(expect, actual), text[:60])
            if data in samples[key]:
                return
            samples[key].add(data)
            print(f"{key} {number}/{i} {name[-64:]} {data[0]} {text!r}", file=sys.stderr)
            seen[key] += 1

        if "error" in b:
            record("readError", None, b["error"])
            continue
        record("contentOffset", a["contentOffset"], b["contentOffset"])
        record("issues", [issue.get("code", issue.get("kind")) for issue in a["issues"]], b["issues"])
        if len(left) != len(right):
            pos = next((j for j, (x, y) in enumerate(zip(left, right))
                        if x["type"] != y["type"] or x.get("sourceStart") != y.get("sourceStart")), min(len(left), len(right)))
            record("blockCount", len(left), len(right), pos)
            totals["unpairedReferenceBlocks"] += len(left)
            continue
        for i, (x, y) in enumerate(zip(left, right)):
            totals["pairedBlocks"] += 1
            for key in KEYS:
                default = {} if key.endswith("Attrs") or key == "attrs" else None
                record(key, x.get(key, default), y.get(key, default), i)
            if "sourceMap" in x:
                totals["maps"] += 1
                record("sourceMap", x["sourceMap"], y.get("sourceMap", []), i)
            record("emphasis", runs(x), runs(y), i)
    print(json.dumps({"compared": dict(totals), "differentChapters": len(affected),
                      "differences": dict(mismatches.most_common())}, indent=2))
    if detail:
        detail.close()
    if not totals["chapters"] or affected:
        sys.exit(1)


if __name__ == "__main__":
    main()
