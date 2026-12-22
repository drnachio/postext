"""Check retained comic source data, grid edits and layout without replacing a reference."""
import argparse
from collections import Counter
from copy import deepcopy
import hashlib
import json
import math
from pathlib import Path
from statistics import median
from xml.etree import ElementTree as ET


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def digest(value):
    canonical = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(canonical.encode()).hexdigest()


def read(path):
    with path.open() as stream:
        values = list(map(json.loads, stream))
    result = {v["key"]: v for v in values}
    check(len(result) == len(values), path, "repeated key")
    return result


def compare(a, b, path, changes):
    if type(a) in (float, int) and type(b) in (float, int):
        delta = abs(a - b)
        if delta:
            changes["maxDelta"] = max(changes["maxDelta"], delta)
        if delta == 0:
            return
    elif type(a) is type(b):
        if isinstance(a, list) and len(a) == len(b):
            for i, (x, y) in enumerate(zip(a, b)):
                compare(x, y, path + [str(i)], changes)
            return
        if isinstance(a, dict) and a.keys() == b.keys():
            for k, x in a.items():
                compare(x, b[k], path + [k], changes)
            return
        if a == b:
            return
    changes["mismatches"] += 1
    if len(changes["first"]) < 4:
        changes["first"].append([".".join(path), str(a)[:96], str(b)[:96]])


def summarize(rows, op):
    return [median(r[op][i] for r in rows if op in r) for i in range(3)]


def samples(record):
    result = {}
    for stat in ("ms", "requests", "bytes"):
        result[stat] = {}
        for op, raw in record[stat].items():
            check(len(raw) == 101 and all(math.isfinite(x) and x >= 0 for x in raw), record["key"], stat, op)
            values = sorted(raw)
            result[stat][op] = [values[i] for i in (50, 95, 99)]
    return result


def rank_fields(req, control):
    pts = req["pts"]
    total = len(req["prepared"]["text"].encode("utf-16-le")) // 2
    table = {(a, b): v for a, b, v in req["widths"]}
    check(len(table) == len(req["widths"]) and (0, total) in table, req["key"], "width table")
    check(pts[-1]["forced"] and pts[-1]["end"] == total and len(control) == 3, req["key"], "last break")
    forced = {i + 1 for i, p in enumerate(pts) if p["forced"]}
    counts = Counter(items=1, widths=len(table), boundaries=len(pts), forced=len(forced) - 1,
                     vertical=int(req["opts"]["vertical"]), rtl=int(req.get("base") == "rtl"),
                     rich=int(req["rich"]), trials=len(control))
    for group in control:
        order = [(c["score"], len(c["lines"])) for c in group]
        check(group and sorted(order) == order, req["key"], "ranking")
        check(len({tuple(c["breaks"]) for c in group}) == len(group), req["key"], "duplicate")
        for c in group:
            ids = c["breaks"]
            check(forced <= set(ids) and ids == sorted(set(ids)), req["key"], "forced or reversed break")
            a = 0
            for index, line in zip(ids, c["lines"], strict=True):
                pt = pts[index - 1]
                end = pt["end"]
                check(line == dict(start=a, end=end, width=table[a, end]), req["key"], line)
                a = pt["next"]
            counts.update(candidates=1, lines=len(ids), wordCuts=c["wordCuts"])
    return counts


def shape_fields(req, control):
    check(0 < len(control) <= 3, req["key"], "shape count")
    counts = Counter(items=1, shapes=len(control))
    for c in control:
        lines = len(c["block"]["lines"])
        readings = len(c.get("rubies", []))
        check(lines == len(c["lines"]) and lines + readings == len(c["ink"]), req["key"], "ink")
        if any(m.get("ruby") for m in req["prepared"]["style"]):
            check(readings, req["key"], "lost reading")
        counts.update(lines=lines, readings=readings, ink=len(c["ink"]), vertical=int(c["vertical"]))
    return counts


def fields(suite, control, req):
    if suite == "catalogue":
        styles = control["styles"]
        check(len({s["id"] for s in styles}) == len(styles) >= 9, req["key"], "styles")
        rows = [*styles, *(r["style"] for r in control["selected"])]
        check(all(s["fontSizePx"] > 0 and s["lineHeight"] > 0 for s in rows), req["key"], "text metrics")
        return dict(catalogues=1, vertical=int(control["vertical"]), styles=len(styles), custom=len(styles)-9,
                    castChoices=len(control["selected"]), italic=sum(bool(s.get("italic")) for s in rows),
                    doubles=sum(bool(s.get("double")) for s in rows), stops=sum("dropFinalStop" in s for s in rows))
    if suite == "strip":
        strips = control["sections"]
        text = req["markdown"].encode("utf-16-le")
        panels = [p for v in strips for p in v["comic"]["panels"]]
        check(strips and len(strips) == req["markdown"].count(":::strip"), req["key"], "strip count")
        for v in strips:
            c = v["comic"]
            at = 2*c["sourceStart"]
            check(text[at:at+16].decode("utf-16-le") == ":::strip", req["key"], "strip origin")
            check(v["sourceStart"] == c["sourceStart"] and v["sourceEnd"] == c["sourceEnd"], req["key"], "range")
            check(sum(line["text"] == "" for line in v["lines"]) == int(not v["floating"]), req["key"], "placeholder")
            check(c["frame"]["width"] == v["frame"]["width"] and c["frame"]["height"] == v["frame"]["height"],
                  req["key"], "physical width or height")
        return dict(books=1, pages=len(control["pages"]), body=len(control["body"]), strips=len(strips),
                    floats=sum(v["floating"] for v in strips), captions=sum("stripCaption" in v for v in strips),
                    numbered=sum("number" in v.get("stripCaption", {}) for v in strips),
                    panels=len(panels), balloons=sum(len(v["comic"]["balloons"]) for v in strips),
                    rtl=sum(v["comic"]["direction"] == "rtl" for v in strips),
                    vertical=int(req["config"]["layout"].get("writingMode", "").startswith("vertical")),
                    letterbox=len(control["letters"]))
    if suite == "drawing":
        commands = [op for page in control for op in page["ops"]]
        kinds = Counter(op[0] for op in commands)
        check(set(kinds) <= {"clip","ground","image","stroke","fill","text","halo"}, req["key"], kinds)
        check(kinds["clip"] and kinds["clip"] == kinds["ground"], req["key"], "panel grounds")
        for op in commands:
            if op[0] == "clip":
                check(op[1][0][0] == "M" and op[1][-1][0] == "Z", req["key"], "panel clip")
            if op[0] == "halo":
                check(op[-1] > 0, req["key"], "halo width")
            if op[0] == "image":
                check(op[1] and min(op[-2:]) > 0, req["key"], "image geometry")
        return dict(books=1, pages=len(control), commands=len(commands),
                    mirrored=sum(t[0] == "image" and t[2][0] == -1 for t in commands),
                    turned=sum(t[0] == "text" and t[2] != [1,0,0,1,0,0] for t in commands),
                    rounded=sum(t[0] == "clip" and any(p[0] == "A" for p in t[1]) for t in commands),
                    dashed=sum(1 for t in commands if t[0] == "stroke" and t[3]), **kinds)
    if suite == "book":
        pages = control["pages"]
        comics = [p for p in pages if "comic" in p]
        panels = [c for p in comics for c in p["comic"]["panels"]]
        text = req["markdown"].encode("utf-16-le")
        check([p["index"] for p in pages] == list(range(len(pages))), req["key"], "page indices")
        check(comics and all(p["columns"] == 1 for p in comics), req["key"], "page columns")
        for p in comics:
            c = p["comic"]
            at = 2*c["sourceStart"]
            check(text[at:at+14].decode("utf-16-le") == ":::page", req["key"], "script start")
            if "spread" in c:
                side = control["binding"] if p["index"] % 2 else ("left" if control["binding"] == "right" else "right")
                check(c["spread"] == side, req["key"], "spread binding")
        return dict(books=1, pages=len(pages), illustrated=len(comics), parity=sum(p["parity"] for p in pages),
                    rightBound=int(control["binding"] == "right"), running=sum(p["footer"] for p in comics),
                    double=sum(p["columns"] == 2 for p in pages), panels=len(panels),
                    rtl=sum(p["comic"]["direction"] == "rtl" for p in comics),
                    spreadSides=sum("spread" in p["comic"] for p in comics),
                    dividers=sum(len(p["comic"]["splitters"]) for p in comics),
                    balloons=sum(len(p["comic"]["balloons"]) for p in comics),
                    pictured=sum("art" in c for c in panels))
    if suite == "illustrated":
        calls = control["requests"]
        pages = control["pages"]
        check(len(pages) == 1 + req["spread"], req["key"], "physical sheets")
        marks = [b for page in pages for b in page["comic"]["balloons"]]
        issues = [w for page in pages for w in page["warnings"]]
        items = [i for c in calls for i in c["items"]]
        areas = [c["panel"] for c in calls]
        count = dict(jobs=1, sheets=len(pages), spreads=int(req["spread"]), strips=int(req["strip"]),
                     panels=sum(len(page["comic"]["panels"]) for page in pages), lettered=len(areas),
                     items=len(items), balloons=len(marks), lines=sum(len(t["lines"]) for b in marks for t in b["text"]),
                     warnings=len(issues), overflow=sum(w["kind"] == "comicBalloonOverflow" for w in issues),
                     rtl=sum(p["direction"] == "rtl" for p in areas),
                     vertical=sum(p["writingMode"] == "vertical" for p in areas),
                     pins=sum("pin" in i for i in items), effects=sum(i["kind"] == "sfx" for i in items))
        for field in ("anchors", "faces", "avoid", "softAvoid", "keepOut", "foreign", "foreignTails", "foreignArt", "over"):
            count[field] = sum(len(p.get(field, [])) for p in areas)
        return count
    if suite == "crossings":
        start = req["crossed"]
        check([p["id"] for p in start] == [p["id"] for p in control], req["key"], "changed placement order")
        return Counter(scenes=1, units=len(start), changed=sum(a != b for a, b in zip(start, control)),
                       adjusted=int(control != start), rtl=int(req["panel"]["direction"] == "rtl"))
    if suite in ("placement", "solve", "origins", "scoring"):
        units = req["units"]
        panel = req["panel"]
        pick = control if suite == "solve" else control["pick"]
        variants = [v for u in units for v in u["variants"]]
        check(len(units) == len(req["main"]) == len(req["identityOfTarget"]) == len(pick["placed"]), req["key"])
        for u, n, link in zip(units, req["main"], req["identityOfTarget"]):
            check(0 < n <= len(u["variants"]), req["key"], "deferred variants")
            if link:
                index, attr = link
                check(u["target"]["point"] == panel["anchors"][index][attr], req["key"], "anchor identity")
        counts = dict(scenes=1, units=len(units), variants=len(variants),
                      deferred=len(variants) - sum(req["main"]), retries=int(pick["extended"]),
                      joins=sum(len(v["bodies"]) > 1 for v in variants),
                      pins=sum("pin" in u for u in units), edgeRequests=sum("position" in u for u in units),
                      linked=sum(link is not None for link in req["identityOfTarget"]),
                      samples=sum(len(v["samples"]) for v in variants), diagnostics=len(pick["diagnostics"]),
                      rtl=int(panel["direction"] == "rtl"), vertical=int(panel["writingMode"] == "vertical"))
        if suite != "solve":
            origins = [points for group in control["options"] for points in group]
            check(len(origins) == len(variants) and all(origins), req["key"], "candidate count")
            evaluations = [v for u in control["scoring"] for v in [u["winner"], *[v for g in u["samples"] for v in g]]]
            counts.update(origins=sum(map(len, origins)), anchors=sum(len(r) for u in control["edges"] for r in u),
                          scores=len(evaluations), terms=sum(len(v["terms"]) for v in evaluations))
        return counts
    if suite == "lettered":
        balloons = control["balloons"]
        texts = [t for b in balloons for t in b["text"]]
        return dict(scenes=1, items=len(req["items"]), balloons=len(balloons), groups=len({b["group"] for b in balloons}),
                    tails=sum("tailTip" in b for b in balloons), paths=sum("shape" in b for b in balloons),
                    lines=sum(len(t["lines"]) for t in texts), sourceUnits=sum(len(t.get("sourceMap", [])) for t in texts),
                    diagnostics=len(control["diagnostics"]))
    if suite == "glyphs":
        items = req["control"]["balloons"] if "local" in req else req["control"]
        check(len(control) == len(items), req["key"], "alternatives")
        blocks = [b for choice in control for b in choice]
        calls = [f for b in blocks for f in b]
        glyphs = [g for f in calls for g in f["glyphs"]]
        missing = [g for g in glyphs if g["gid"] == 0]
        if req["key"].startswith("episode/"):
            check(not missing, req["key"], "new missing glyph in the published episode")
        return dict(items=1, shapes=len(control), blocks=len(blocks), calls=len(calls),
                    glyphs=len(glyphs), absent=len(missing), affected=int(bool(missing)),
                    empty=sum(not f["text"] for f in calls),
                    rtl=sum(f["rtl"] for f in calls), tracked=sum(f["tracking"] != 0 for f in calls),
                    rotated=sum(f["transform"][1] != 0 for f in calls),
                    scaled=sum(f["transform"][0] not in (0, 1) for f in calls),
                    displaced=sum(bool(g["xOffset"] or g["yOffset"]) for g in glyphs))
    if suite == "ranking":
        return rank_fields(req, control)
    if suite == "typeset":
        return shape_fields(req, control)
    if suite == "presets":
        check(set(control) == {"speech", "thought", "whisper", "shout", "radio", "inner", "caption", "note", "sfx"},
              "missing preset")
        return Counter(languages=1, styles=len(control))
    if suite == "balloons":
        body = control["body"]
        check(body["hull"] and body["core"], "empty body")
        check(len(control["tails"]) == 8 and all(x is None for x in control["tails"][5:]), "unexpected tail")
        tails = [t for t in control["tails"] if t]
        paths = [body["cmds"], control["moved"]["cmds"], control["neck"]]
        for tail in tails:
            paths.extend([tail["cmds"], tail.get("body", [])])
        check(len(control["svg"]) == len(paths), "path coverage")
        return Counter(bodies=1, hull=len(body["hull"]), core=len(body["core"]), targets=8, tails=len(tails),
                       spiked=sum("body" in t for t in tails), necks=int(bool(control["neck"])),
                       dashed=int(bool(control["dash"])), paths=len(paths),
                       commands=sum(map(len, paths)), points=sum(len(cmd["pts"]) for p in paths for cmd in p))
    if suite == "segments":
        previous = 0
        counts = Counter(strings=1)
        for end, word in control:
            check(end > previous and isinstance(word, bool), "bad boundary", end)
            previous = end
            counts["segments"] += 1
            counts["words"] += word
        counts["units"] += previous
        return counts
    if suite == "dialogue":
        counts = Counter(chapters=1, items=len(control["read"]))
        check(len(control["controls"]) == 2, "orientation")
        for group in control["controls"]:
            check(len(group) == len(control["read"]), "coverage")
            for item in group:
                p = item["prepared"]
                n = len(p["text"].encode("utf-16-le")) // 2
                check(n == len(p["source"]) == len(p["style"]), "positions")
                check(item["breaks"][-1]["end"] == n, "missing final break")
                counts["variants"] += 1
                counts["units"] += n
                counts["marked"] += item["marked"]
                counts["breaks"] += len(item["breaks"])
                counts["affected"] += item["breaks"] != item["simple"]
                counts["inWord"] += sum(bool(b.get("inWord")) for b in item["breaks"])
        return counts
    if suite == "spreads":
        counts = Counter(chapters=1)
        for group in control:
            for pair in group:
                left, right = pair["halves"]
                joined = pair["joined"]
                check(pair["partner"], "unpaired controls")
                check(joined["frames"] == left["comic"]["frames"], "joined frame contract changed")
                counts["pairs"] += 1
                counts["panels"] += len(joined["panels"])
                counts["legacyFrames"] += len(joined["frames"])
                counts["partial"] += len(joined["panels"]) != len(joined["frames"])
                for side, part in zip(("left", "right"), (left, right)):
                    page = part["comic"]
                    check(page["spread"] == side and not page["balloons"], side)
                    check(len(part["continues"]) == len(page["panels"]) == len(page["frames"]), side)
                    counts["pieces"] += len(page["panels"])
                    counts["continues"] += sum(part["continues"])
                    counts["warnings"] += len(part["warnings"])
        return counts
    if suite == "transfers":
        check(all(len(group) == 3 for group in control), "flow variants")
        return Counter(chapters=1, strips=len(control), placements=3 * len(control),
                       panels=sum(len(view["panels"]) for group in control for view in group))
    if suite == "outlines":
        check(len(control["svg"]) == len(control["outlines"]), "outlines")
        counts = Counter(chapters=1, panels=len(control["outlines"]))
        for group in control["svg"]:
            check(len(group) == 3, "missing SVG variants")
            for svg in group:
                root = ET.fromstring(svg)
                check(root.tag in ("svg", "{http://www.w3.org/2000/svg}svg"), root.tag)
                counts["svg"] += 1
                counts["bytes"] += len(svg.encode())
        return counts
    if suite == "strokes":
        check(len(control["points"]) == len(control["paths"]), "strokes")
        return Counter(chapters=1, paths=len(control["paths"]), points=sum(map(len, control["points"])))
    if suite == "crops":
        c = control["crop"]
        return Counter(crops=1, letterbox=c["letterbox"], fallback=c["fallback"], outside=len(control["outside"]),
                       points=len(control["points"]), rectangles=len(control["boxes"]))
    if suite == "sizes":
        return Counter(strips=1, measures=len(control["views"]),
                       padding=sum("padding" in view for view in control["views"]))
    if suite == "plates":
        counts = Counter(chapters=1)
        for view in control:
            for page in view:
                comic = page["comic"]
                check(not comic["balloons"], "unexpected lettering")
                counts["frames"] += len(comic["frames"])
                counts["panels"] += len(comic["panels"])
                counts["warnings"] += len(page["warnings"])
                counts["views"] += 1
                counts[comic["direction"]] += 1
                counts["leaves"] += "leaf" in page
                counts["insets"] += sum(frame["layer"] > 1 for frame in comic["frames"])
                for panel in comic["panels"]:
                    counts["art"] += "art" in panel
                    counts["overlays"] += "pop" in panel
                    counts["alternatives"] += "altText" in panel
                    if "art" in panel:
                        counts["mirrored"] += panel["art"]["mirrored"]
                        counts["letterbox"] += panel["art"]["letterbox"]
        return counts
    if suite == "grids":
        return Counter(grids=1, issues=len(control["parsed"]["issues"]), leaves=len(control["leaves"]),
                       views=len(control["layout"]), cells=sum(len(v["cells"]) for v in control["layout"]),
                       edits=len(control["edits"]), hits=sum(len(cell) for view in control["hits"] for cell in view))
    counts = Counter(chapters=1)
    for block in control:
        counts[block["kind"]] += 1
        counts["spread"] += "spread" in block["attrs"]
        counts["panels"] += len(block["panels"])
        for panel in block["panels"]:
            counts["text"] += "text" in panel
            counts["items"] += len(panel["items"])
            for item in panel["items"]:
                counts["spans"] += len(item["spans"])
                counts["mapped"] += len(item["sourceMap"])
    return counts


# Two larger generated sets get a single digest over ordered inputs
# and complete outputs for each suite. Captured at 4d2aaafd9.
PAIRS = {
    "matrix": {
        "dialogue": "3e510888b6d25062bcfabe28e6f3442d349690198c885a739698b86b1d631422",
        "segments": "f3dc806c7c7967b642ce33dea9dba5f7db74ab0e1c1b93bb129d52eb45b1b58b",
    },
    "adjacent": {
        "dialogue": "8066bfe327d113f77b907fc0a5509538d76be0c545f612ab697b032018dacd02",
        "segments": "092004b046092dca2338f64cb417e5bc3dd8b2b410989b41e7ba603a93a973f2",
    },
}


# Only these eight raw maps and their two normalized projections
# changed. Restore the complete old maps for the original digest.
def before_reference_fix(key, value):
    changes = {
        "s/7/26": ([21, 22, 24, 27, 28, 29], [21, 22, 24, 25, 28, 29]),
        "s/9/25": ([21, 22, 24, 27, 28, 29], [21, 22, 24, 25, 28, 29]),
        "s/10/25": ([21, 22, 25, 29, 30, 31], [21, 22, 25, 26, 30, 31]),
        "s/12/15": ([21, 22, *range(35, 40)], [21, 22] + [40] * 5),
        "s/12/16": ([21, 22, *range(35, 40)], [21, 22] + [40] * 5),
        "s/12/17": ([21, 22, *range(35, 42)], [21, 22] + [42] * 7),
        "s/12/18": ([21, 22, *range(36, 56)], [21, 22] + [56] * 20),
        "s/12/20": ([21, 22, 31, 31, 31, 43, 44], [21, 22] + [45] * 5),
    }
    if key not in changes:
        return value
    expected, old = changes[key]
    original = deepcopy(value)
    for item in (original["read"][0], *(v[0]["prepared"] for v in original["controls"])):
        check(item["source"] == expected, key, "changed adjacent reference or escape map")
        item["source"] = old
    return original


def before_separator_fix(control):
    """Reconstruct exactly the three incorrect arrays in the pinned 1.149.1 control."""
    raw = [40, 41, 42, 43, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 56, 57, 58, 59, 60]
    original = deepcopy(control)
    item = original["read"][0]
    check(item["source"] == raw, "letter/18", "literal separator map")
    item["source"] = [40] + [61] * 18
    for group in original["controls"]:
        item = group[0]["prepared"]
        check(item["source"] == raw[:15], "letter/18", "prepared separator map")
        item["source"] = [40] + [61] * 14
    return original


def verify_spare_rounding(old, new):
    # The limiting clearance point is (42.80065149746595, 94.41)
    # relative to the centre, at the same winning height on both paths.
    from decimal import Decimal, localcontext

    def axis(shape):
        return shape["bodies"][0]["axes"]

    b = axis(old)["b"]
    check(b == axis(new)["b"] == 129.16686489197824, "different height")
    exponent = 2.2
    for digits in (65, 110):
        with localcontext() as context:
            context.prec = digits
            y = Decimal(94.41 / b)
            raised = float(y ** Decimal(exponent))
            divisor = float(Decimal(1 - raised) ** Decimal(1 / exponent))
            check(raised == 0.5017728212357624 and divisor == 0.7285628237948116, digits)
            check(axis(new)["a"] == 42.80065149746595 / divisor, "direct horizontal radius")
            check(axis(old)["a"] == 42.80065149746595 / math.nextafter(divisor, 0), "original radius")


def check_alternatives(path, inputs, reference):
    """Check all geometry, including the alternatives that did not win."""
    direct = read(path)
    check(direct.keys() == inputs.keys(), "panel coverage")
    counts = Counter()
    for key, row in inputs.items():
        control = direct[key]["control"]
        variants = [u["variants"] for u in row["units"]]
        expected = dict(main=row["main"], variants=variants, pick=reference[key]["control"])
        changes = dict(first=[], mismatches=0, maxDelta=0)
        compare(expected, control, [key], changes)
        counts.update(panels=1, choices=len(variants), exactPanels=int(not changes["mismatches"]))
        check(control["main"] == row["main"] and control["pick"] == expected["pick"], key, "changed selection")
        for i, (group, actual) in enumerate(zip(variants, control["variants"], strict=True)):
            for j, (old, new) in enumerate(zip(group, actual, strict=True)):
                diff = dict(first=[], mismatches=0, maxDelta=0)
                compare(old, new, [], diff)
                counts.update(variants=1, bodies=len(old["bodies"]), exact=int(not diff["mismatches"]))
                if not diff["mismatches"]:
                    continue
                # One reflowed spare uses a power which rounds one bit
                # differently on 1.x arm64. Pin both *entire* alternatives
                # and require identical winners, poses and diagnostics.
                check((key, i, j) == ("episode/ar/0/1", 0, 5), key, i, j, diff)
                check(digest(old) == "aff74da41ef506cd0220fba8d684d6e56ec2314f3430154fd8b10ea63cff988d",
                      "changed reference spare")
                check(digest(new) == "c656b3914ba3790aeb827a4fb902f30a5a167a0858bead84c8018b9ceb554153",
                      "changed direct spare")
                check(expected["pick"]["placed"][0]["variant"] == 4 and j >= row["main"][i], key, "spare won")
                check(changes["mismatches"] == diff["mismatches"] == 231, key, changes)
                verify_spare_rounding(old, new)
                print(key, "unused alternative", j, diff["mismatches"], "maximum delta", diff["maxDelta"])
        if changes["mismatches"]:
            check(key == "episode/ar/0/1" and changes["mismatches"] == 231, changes)
    print("full panel alternatives", dict(counts))


def drawing_evidence(key, native, other, expected, changes, counts, record):
    """Compare unrounded traces. Independently account for the one observed sum."""
    ref = other["control"]
    check(native == ref and digest(native) == digest(ref), key, "changed native vs bare WASM command stream")
    counts["uncutMatched"] += 1
    counts["listCommands"] += native["count"]
    for raw in native["raw"]:
        for part in raw:
            counts["native_" + part[0]] += 1
            if part[0] == "glyphs":
                counts["positioned"] += len(part[2])
    if "display" in other:
        values = sorted(other["display"])
        check(len(values) == 101 and all(math.isfinite(x) and x >= 0 for x in values), key, "WASM samples")
        record["bare"] = dict(display=[values[i] for i in (50, 95, 99)])
    if key != "comic-double-spread/content.en.md":
        check(not changes["mismatches"], key, changes)
        return
    page = 1
    index = 19
    before = expected[page]["ops"][index]
    now = native["pages"][page]["ops"][index]
    check(before[:2] == now[:2] == ["text", "my beret!"], key, "right leaf draw")
    matches = [item for item in native["raw"][page] if item[:3] == ["balloon", 3, 2]]
    check(len(matches) == 1, key, "lettering origin")
    _, _, _, matrix, dx, x, lines = matches[0]
    line, inset = lines[1]
    check(matrix == [1, 0, 0, 1, dx, 0] and line == now[1], key, "expected translation")
    check(changes["mismatches"] == 1 and changes["first"][0][0] == "1.ops.19.3.4", key, changes)
    check((x + dx) + inset == before[3][4] and (x + inset) + dx == now[3][4], key, "addition order", changes)
    check(changes["maxDelta"] == math.ulp(before[3][4]), key, changes)
    record["addition"] = dict(board=x, offset=dx, inset=inset, original=before[3][4], rust=now[3][4])


def audit(args, suite, old):
    captures = {}
    source = {"widths": "ranking", "origins": "placement", "scoring": "placement"}.get(suite, suite)
    for host in ("wasm", "native"):
        base = args.controls / host
        captures[host] = [read(base / f"{source}-{kind}.jsonl") for kind in ("inputs", "results")]
    (inputs, wasm), (other, node) = captures.values()
    check(inputs == other and inputs.keys() == wasm.keys() == node.keys(), suite, "inconsistent inputs")
    path = getattr(args, suite)
    rust = read(path) if path else {}
    peers = {}
    if args.drawing_peer:
        check(suite == "drawing" and rust and old, "use --drawings --drawing and --before with --drawing-peer")
        peers = read(args.drawing_peer)
        check(peers.keys() == inputs.keys(), "missing bare WASM cases")
    if path:
        check(rust.keys() == inputs.keys(), suite, "missing native cases")
    if old:
        check(old.keys() == inputs.keys(), suite, "coverage")
    if suite == "illustrated" and any("change" in r for r in inputs.values()):
        base = Path(__file__).parent.parent / "results/comics-illustrated-before.json"
        previous = json.loads(base.read_text())["illustrated"]["rows"]
        check(inputs.keys() == previous.keys(), "changed edit sample")
        for key, row in inputs.items():
            source = {k:v for k,v in row.items() if k != "change"}
            edited = wasm[key]["control"]
            original = edited["original"]
            check(previous[key]["proof"] == dict(input=digest(source), original=digest(original)),
                  key, "changed unedited control")
            change = row["change"]
            target = max(original["requests"], key=lambda r: len(r["items"]))["items"][0]
            inserted = next(i for r in edited["requests"] for i in r["items"] if i["id"] == target["id"])
            at = target["sourceMap"][-1] + 1
            check(change == dict(at=at-row["v"]["sourceOffset"], insert="!", target=target["id"]),
                  key, "changed edit")
            check(inserted["sourceMap"] == [*target["sourceMap"], at]
                  and inserted["text"][-1]["text"] == target["text"][-1]["text"] + "!",
                  key, "missing edit")
            for host in (wasm, node):
                check(set(host[key]["ms"]) == {"source","edit","undo","encode"}, key, "edit timings")
    if suite == "illustrated" and len(inputs) in (16, 48):
        expected = {
            16: "9b0c572db16d08eb4ea9c80c57d7de984a815eb48fb65ada1e3dbd14e813b2d9",
            48: "e760d587f117d2622d04e6bda90e6a19b7c91a90033de105c1cd35850d1024f6",
        }
        check(args.smoke, "use the full timed selection")
        check(digest([(req, wasm[k]["control"]) for k, req in inputs.items()]) == expected[len(inputs)],
              "changed lettered sheet controls")
    if args.scans:
        proof = digest([(req, wasm[k]["control"]) for k, req in inputs.items()])
        check(proof == "9edb14389424190b8a0b86cb03730d63b609858e8b2faf943fb24f9fcfb808c3",
              "changed candidate scan controls", proof)
    if args.pairs:
        def control_for_digest(key):
            value = wasm[key]["control"]
            return before_reference_fix(key, value) if args.reference_fix and suite == "dialogue" else value
        proof = digest([(req, control_for_digest(k)) for k, req in inputs.items()])
        check(proof == PAIRS[args.pairs][suite], suite, "changed pair corpus", proof)
    counts = Counter()
    rows = {}
    for key, req in inputs.items():
        w, n = wasm[key], node[key]
        check((w["host"], n["host"]) == ("wasm", "native"), key)
        check(w["control"] == n["control"], key, "original hosts differ")
        control = w["control"]
        ref = dict(input=digest(req), original=digest(control))
        if old:
            comparison = ref
            if args.separator_fix and suite == "dialogue" and key == "letter/18":
                comparison = dict(ref, original=digest(before_separator_fix(control)))
            check(comparison == old[key]["proof"], key, "control changed")
        if suite == "widths":
            # The original ranking inputs include the complete direct
            # measurements. Verify their digest above before projection.
            fields_to_check = ("prepared", "pts", "base", "widths", "rich", "japanese")
            control = {f: req[f] for f in fields_to_check if f in req}
            counts.update(items=1, widths=len(req["widths"]), boundaries=len(req["pts"]),
                          units=len(req["prepared"]["source"]))
        else:
            counts.update(fields(suite, control, req))
        if suite == "origins":
            control = {f: control[f] for f in ("view", "options", "edges")}
        if suite == "scoring":
            control = control["scoring"]
        row = rows[key] = dict(proof=ref)
        if suite != "widths":
            row.update(wasm=w["ms"], node=n["ms"])
        if not args.smoke:
            check(n["count"] == w["count"] == 101, key, "host sample count")
        if not rust:
            continue
        direct = rust[key]
        if "parsed" in direct:
            parsed = direct["parsed"]
            counts["directives"] += sum(b in ("directive/page", "directive/strip") for b in parsed["blocks"])
            row["markdown"] = dict(sha256=digest(parsed), blocks=len(parsed["blocks"]),
                                   diagnostics=parsed["diagnostics"])
            if old and "markdown" in old[key]:
                check(row["markdown"] == old[key]["markdown"], key, "changed block kinds or parser diagnostics")
        if "control" in direct:
            changes = dict(mismatches=0, first=[], maxDelta=0)
            actual = direct["control"]
            if suite == "drawing":
                row["uncut"] = dict(sha256=digest(actual), commands=actual["count"])
                actual = actual["pages"]
            if suite == "glyphs" and actual and isinstance(actual[0], dict):
                # See positions.mjs for the independent source and affine checks.
                actual = [choice["commands"] for choice in actual]
            compare(control, actual, [], changes)
            if peers:
                drawing_evidence(key, direct["control"], peers[key], control, changes, counts, row)
                if "uncut" in old[key]:
                    check(row["uncut"] == old[key]["uncut"] and changes == old[key]["comparison"],
                          key, "uncut or projected native command change")
            row["comparison"] = changes
            counts["matched"] += changes["mismatches"] == 0
            counts["different"] += changes["mismatches"]
            if changes["mismatches"] and counts["different"] <= 25:
                print(key, changes["first"])
        if not args.smoke:
            row["rust"] = samples(direct)
            if suite == "illustrated" and "change" in req:
                for series in row["rust"].values():
                    check(set(series) == {"source","edit","undo","encode"}, key, "incomplete edit timings")
            if suite == "lettered":
                for series in row["rust"].values():
                    check(set(series) == {"cached", "fresh"}, key, "incomplete panel timings")
    if args.alternatives:
        check_alternatives(args.alternatives, inputs, wasm)
    print(suite, dict(counts))
    if args.require and path:
        check(counts["matched"] == len(rows), suite, counts)
    if not args.smoke:
        if peers:
            print("bare display", summarize([r["bare"] for r in rows.values()], "display"))
        for host in (("rust",) if suite == "widths" else ("wasm", "node", "rust")):
            if host == "rust" and not path:
                continue
            series = [r[host]["ms"] if host == "rust" else r[host] for r in rows.values()]
            for op in sorted({op for r in series for op in r}):
                detail = [summarize([r["rust"][k] for r in rows.values()], op)[0]
                          for k in ("requests", "bytes")] if host == "rust" else []
                print(host, op, [round(v, 7) for v in summarize(series, op)], *detail)
    return dict(counts=counts, rows=rows)


def main(args):
    previous = json.loads(args.before.read_text()) if args.before else {}
    if args.pairs:
        check(args.letters and args.smoke and not previous, "use --letters --smoke for generated pairs")
    if args.reference_fix:
        check(args.pairs == "adjacent", "--reference-fix requires --pairs adjacent")
    if args.separator_fix:
        check(args.letters and "letter/18" in previous.get("dialogue", {}).get("rows", {}),
              "--separator-fix requires the original dialogue capture")
    result = {"samples": 101, "percentiles": [50, 95, 99]}
    suites = ("crops", "sizes", "plates") if args.art else ("grids", "scripts")
    if args.letters:
        suites = ("segments", "dialogue")
    if args.widths:
        check(args.lines and previous, "--widths requires --lines and --before")
    if args.lines:
        suites = ("ranking", "typeset")
        if args.widths:
            suites += ("widths",)
    if args.routing:
        suites = ("crossings",)
    if args.probes:
        suites = ("placement",)
        if args.origins:
            suites += ("origins",)
        if args.scoring:
            suites += ("scoring",)
    if args.alternatives:
        check(args.smoke and args.stage == "solve" and args.before, "alternatives need solve controls and --smoke")
    if args.scans:
        check(args.smoke and args.stage == "solve", "--scans requires --solved --stage solve --smoke")
    if args.stage:
        check(args.solved, "--stage requires --solved")
    if args.solved:
        suites = (args.stage,) if args.stage else ("solve", "lettered")
    if args.catalogues:
        suites = ("catalogue",)
    if args.strips:
        suites = ("strip",)
    if args.volumes:
        suites = ("book",)
    if args.drawings:
        suites = ("drawing",)
    if args.books:
        suites = ("illustrated",)
    if args.painting or args.panel_paint:
        suites = ("glyphs",)
        filename, stage = (("comics-panels-before.json", "lettered") if args.panel_paint
                           else ("comics-lines-before.json", "typeset"))
        pinned = Path(__file__).parent.parent / "results" / filename
        expected = json.loads(pinned.read_text())[stage]["rows"]
        actual = read(args.controls / "wasm" / "glyphs-inputs.jsonl")
        check(actual.keys() == expected.keys(), "changed lettering inputs")
        for key, row in actual.items():
            check(digest(row["control"]) == expected[key]["proof"]["original"], key, "changed 1.x blocks")
    if args.contours:
        suites = ("presets", "balloons")
    if args.sheets:
        suites = ("spreads", "transfers", "outlines", "strokes")
    for suite in suites:
        source = {"widths": "ranking", "origins": "placement", "scoring": "placement"}.get(suite, suite)
        result[suite] = audit(args, suite, previous[source]["rows"] if previous else {})
    if args.output:
        check(not args.smoke, "a smoke check has no timings")
        with args.output.open("x") as stream:
            print(json.dumps(result, ensure_ascii=False, separators=(",", ":"), allow_nan=False), file=stream)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("controls", type=Path)
    group = p.add_mutually_exclusive_group()
    group.add_argument("--art", action="store_true")
    group.add_argument("--catalogues", action="store_true")
    group.add_argument("--books", action="store_true")
    group.add_argument("--volumes", action="store_true")
    group.add_argument("--strips", action="store_true")
    p.add_argument("--strip", type=Path)
    p.add_argument("--book", type=Path)
    group.add_argument("--drawings", action="store_true")
    p.add_argument("--drawing", type=Path)
    p.add_argument("--drawing-peer", type=Path)
    p.add_argument("--catalogue", type=Path)
    p.add_argument("--illustrated", type=Path)
    group.add_argument("--sheets", action="store_true")
    group.add_argument("--letters", action="store_true")
    group.add_argument("--contours", action="store_true")
    group.add_argument("--lines", action="store_true")
    group.add_argument("--routing", action="store_true")
    p.add_argument("--crossings", type=Path)
    group.add_argument("--probes", action="store_true")
    group.add_argument("--solved", action="store_true")
    p.add_argument("--placement", type=Path)
    p.add_argument("--origins", type=Path)
    p.add_argument("--scoring", type=Path)
    p.add_argument("--scans", action="store_true")
    p.add_argument("--stage", choices=("solve", "lettered"))
    p.add_argument("--solve", type=Path)
    p.add_argument("--lettered", type=Path)
    p.add_argument("--alternatives", type=Path)
    group.add_argument("--painting", action="store_true")
    group.add_argument("--panel-paint", action="store_true")
    p.add_argument("--glyphs", type=Path)
    p.add_argument("--widths", type=Path)
    p.add_argument("--ranking", type=Path)
    p.add_argument("--typeset", type=Path)
    p.add_argument("--presets", type=Path)
    p.add_argument("--balloons", type=Path)
    p.add_argument("--dialogue", type=Path)
    p.add_argument("--segments", type=Path)
    p.add_argument("--spreads", type=Path)
    p.add_argument("--transfers", type=Path)
    p.add_argument("--outlines", type=Path)
    p.add_argument("--strokes", type=Path)
    p.add_argument("--crops", type=Path)
    p.add_argument("--sizes", type=Path)
    p.add_argument("--plates", type=Path)
    p.add_argument("--scripts", type=Path)
    p.add_argument("--grids", type=Path)
    p.add_argument("--output", type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--separator-fix", action="store_true", help="check the exact #2602 map correction")
    p.add_argument("--pairs", choices=PAIRS)
    p.add_argument("--reference-fix", action="store_true", help="check the exact #2604 offset corrections")
    p.add_argument("--smoke", action="store_true")
    p.add_argument("--require", action="store_true")
    main(p.parse_args())
