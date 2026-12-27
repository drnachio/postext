"""Compare exposed parser fields without changing the reference or rounding positions."""
import argparse
import collections
import itertools
import json
import re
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


def bases(text):
    """The words of a text without the readings written in it."""
    return re.sub(r"\{([^{}|]+)\|[^{}]*\}", r"\1", text)


def chip(text):
    """The words of a chip, or the right answer of an exercise, without marks."""
    parts = re.sub(r"[*_^~\s\\]", "", bases(text)).split("|")
    return next((p[1:-1] for p in parts if p.startswith("(") and p.endswith(")")), parts[0])


def inline(block):
    """What the runs of a text say besides their words: links, references, formulas, notes, styles."""
    if "sourceStart" in block and "inline" in block:
        out = [tuple(x) for x in block["inline"]]
    else:
        out = []
        places = block.get("sourceMap", [])
        for c in block.get("inlineCode", []):
            shown = [i for i, at in enumerate(places) if c["start"] <= at < c["end"]]
            if shown:
                out.append((shown[0], shown[-1] + 1, "code", ""))
        end = 0
        for span in block.get("spans", []):
            start = end
            end += len(span["text"].encode("utf-16-le", "surrogatepass")) // 2
            for link in span.get("links", []):
                if link.get("href"):
                    out.append((start + link["start"], start + link["end"], "link", link["href"]))
            for key, name, field in (("ref", "ref", "resourceId"), ("footnote", "note", "id"), ("math", "math", "tex"),
                                     ("citation", "cite", "raw"), ("ruby", "ruby", "text"), ("charStyle", "style", "style"),
                                     ("swatch", "swatch", "color")):
                if span.get(key):
                    out.append((start, end, name, span[key].get(field)))
            if span.get("script"):
                out.append((start, end, "script", span["script"]))
            if span.get("smallCaps"):
                out.append((start, end, "smallcaps", ""))
            if span.get("chip"):
                out.append((start, end, "chip", "".join(s["text"] for s in span["chip"]["spans"])))
    # A chip keeps its words as written here, and in runs in 1.x. The number of a
    # line of code gets its link later here. Code that crosses a line end is code
    # only here.
    out = [(a, b, k, chip(v) if k == "chip" else v) for a, b, k, v in out if not (k == "link" and v.startswith("#lst:"))]
    merged = []
    for start, end, kind, value in sorted(out, key=lambda x: (x[2], x[0], x[1])):
        if merged and merged[-1][2:] == [kind, value] and merged[-1][1] == start and kind in ("link", "code", "style", "smallcaps"):
            merged[-1][1] = end
        else:
            merged.append([start, end, kind, value])
    return merged


def marks(block, name):
    """The entries of the index, or the names of the places, that a block holds."""
    if "sourceMap" in block and "spans" not in block or "annotations" in block or "spans" not in block:
        return sorted(a[2].get("term") or bases(a[1]) for a in block.get("annotations", []) if a[0] == name)
    key = {"index": "indexMarks", "anchor": "anchorMarks"}[name]
    return sorted(m["anchorId"] if name == "anchor" else "!".join(m["path"]) for m in block.get(key, []))


def accepted(left, right, totals):
    """Undo in the native blocks two forms given on purpose: an ornament read as a group around
    a paragraph (ADR 327), and the fixed space after a dash that opens a line of dialogue."""
    out = []
    i = 0
    rules = {x["sourceStart"]: x for x in left if x["type"] == "directive"}
    while i < len(right):
        at = right[i].get("sourceStart")
        group = right[i:i + 3]
        if (at in rules and [b["type"] for b in group] == ["containerStart", "paragraph", "containerEnd"]
                and all(b.get("sourceStart") == at for b in group)):
            out.append(rules[at])
            totals["ornaments"] += 1
            i += 3
            continue
        out.append(right[i])
        i += 1
    if len(left) == len(out):
        for x, y in zip(left, out):
            a, b = x.get("text", ""), y.get("text", "")
            if a != b and a[1:2] == " " and b == a[0] + "\xa0" + a[2:] and a[0] in "–—":
                y["text"] = a
                totals["dialogueSpaces"] += 1
    return out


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
        right = accepted(left, right, totals)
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
        # 1.x reports these two apart from the parser. It says nothing when a block of
        # references, a table of contents or the like is never closed. This engine does.
        expected = [issue.get("code", issue.get("kind")) for issue in a["issues"]]
        found = [s for s in b["issues"] if s not in ("invalidFrontmatter", "glossaryUndefinedTerm")]
        for code in set(found):
            extra = found.count(code) - expected.count(code)
            if code == "unclosedContainer" and extra > 0:
                totals["containersOnlyNative"] += extra
                expected += [code] * extra
        record("issues", sorted(expected), sorted(found))
        if "places" in b:
            places = [[i["kind"], i["sourceStart"], i["sourceEnd"]] for i in a["issues"]]
            record("issuePlaces", [], [p for p in places if p not in b["places"]])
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
            record("inline", inline(x), inline(y), i)
            record("indexMarks", marks(x, "index"), marks(y, "index"), i)
    print(json.dumps({"compared": dict(totals), "differentChapters": len(affected),
                      "differences": dict(mismatches.most_common())}, indent=2))
    if detail:
        detail.close()
    if not totals["chapters"] or affected:
        sys.exit(1)


if __name__ == "__main__":
    main()
