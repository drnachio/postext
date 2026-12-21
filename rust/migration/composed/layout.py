"""Verify live page placement against the unchanged TypeScript corpus."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import subprocess
from compare import difference
from verify import BASE, digest, select_cases, verify, traces


TIMED = {
    "jumps": ("short", "later", "split", "double", "idml-book-flow-0"),
    "spacing": ("quote", "numbered-across-ten", "collapsed-larger"),
    "figures": ("catalog", "figure-lines", "mixed-language"),
    "swatch": ("attached", "round", "wrap"),
    "insets": ("plain", "two-styles", "cut"),
    "spreads": ("center", "cards", "shrink"),
    "groupbox": ("placed", "cell", "cell-first"),
    "stacks": ("fits", "two-donors", "minimum-all"),
    "stackflow": ("answer-32", "next-22", "middle-18"),
    "templateflow": ("explicit-14", "narrow", "answer-long"),
    "scalars": ("ascii", "owl", "family"),
    "greedy": ("plain", "double", "bold"),
    "framelists": ("shared", "own-bullets", "across"),
    "tasks": ("drawn", "character", "continuation"),
    "listflow": ("numbers-tight", "bullets-narrow", "tab-same"),
    "modular": ("grow", "nested", "turn-grid"),
    "cells": ("below", "three", "nested"),
    "cards": ("below", "three", "nested"),
    "foldflow": ("right-19", "narrow", "magazine"),
    "pagemarks": ("left-numbered", "long", "named"),
    "terminal": ("single-74", "to-marked-83", "cards-32"),
    "refit": ("sparse-original", "sparse-triple", "dense-first"),
    "inherit": ("frame-chain", "nested-list", "frame-long"),
    "contents": ("frame-basic", "frame-wrapped", "frame-parts"),
    "links": ("same-prose", "narrow-prose", "triple-repeat"),
    "sideways": ("vertical-optimal-words", "narrow-optimal-accent", "vertical-justify-year"),
    "exclusions": ("control", "masks", "picture-triangle"),
    "catalog": ("bare-id", "partial", "custom", "example-en", "figure-es"),
    "labels": ("plate", "unknown", "bare", "punctuated", "prefix-0"),
    "tall": ("unbounded", "enabled", "both", "page-and-frame", "continue-false-284"),
    "peers": ("ample", "sibling", "two", "spread", "shortage"),
    "pictures": ("tall", "contour", "inline"),
    "obstructed": ("rich", "rich-disabled", "optimal-0-83"),
    "ribbons": ("h-both", "v-both", "v-stack"),
    "autosize": ("ltr-auto-167", "ltr-below-fit", "rtl-beside-fit"),
    "ribbonfit": ("h-fit-167", "v-multi", "r-fit-187"),
    "initials": ("default", "lead", "linked-change"),
    "sinks": ("opening-126", "raised-211", "lead-420"),
    "symbols": ("he-auto", "he-explicit", "mixed-explicit"),
    "threadwrap": ("end-second", "end-three-both", "repeat-marks", "template-border"),
    "splitwrap": ("end-plain", "end-hard", "repeat-three", "template-marks"),
    "journal": ("en-title", "es-quoted", "es-combined", "de-tail"),
    "storyend": ("single-one", "chain-head", "repeat-last", "template-empty-next"),
    "snakes": ("2-middle", "3-article", "3-spacing", "4-series-19"),
    "ruby": ("base", "group", "long", "vertical-per-char", "vertical-manual"),
    "aligned": ("start-tea", "decimal-comma", "end-narrow", "mix-price", "table-40"),
    "caps": ("inline", "marks", "wrap"),
    "columns": ("odd-lines", "keep-heading", "prose-heading"),
}


def lines(frame):
    if "lines" in frame:
        return frame["lines"]
    return [line for block in frame["content"] for line in block["lines"]]


def verify_wrapped_tabs(target, expected):
    """Prove #2519 changed only the seven printed tab ranges and six centre hits."""
    path = target / "expected.ndjson"
    data = path.read_bytes()
    source = {r["key"]: r["markdown"] for r in map(json.loads, traces(target / "inputs.ndjson"))}
    changes = {"start-narrow": (37, 47, None)}
    for align in ("decimal", "center", "end"):
        changes[align + "-first-wide"] = (25, 46, 13) if align == "center" else (25, 50, 14)
        changes[align + "-justify"] = (25, 73, 26)
    for raw in traces(path):
        record = json.loads(raw)
        key = record["key"]
        if key not in changes:
            continue
        a, b, hit = changes.pop(key)
        frame = record["layout"]["pages"][0]["frames"][0]
        text, x, y = lines(frame)[1][:3]
        assert (x, y) == (a, b) and source[key][a:b] == ":tab " + text[1:] and text.startswith("\t")
        old_end = b + int(hit is not None)
        start = json.dumps(text)
        pair = f'[{start},{a},{b},'.encode()
        assert raw.count(pair) == 1
        back = raw.replace(pair, f'[{start},{a+5},{old_end},'.encode())
        if hit is not None:
            def hits(i, lo, hi):
                def span(start, end):
                    return {"kind": "markdown", "start": start, "end": end}
                values = [["text", f"cp0:body-c0@{i}", span(26+i, 27+i)],
                          ["line", "cp0:body-c0:l1", span(lo, hi)]]
                return json.dumps(values, separators=(",", ":"))[1:-1].encode()

            new = hits(hit, a, b)
            assert back.count(new) == 1
            back = back.replace(new, hits(hit+1, a+5, old_end))
        assert data.count(raw) == 1
        data = data.replace(raw, back)
    assert not changes and digest(data) == expected, "changes outside the seven wrapped tab intervals in #2519"
    print("Verified seven corrected lines and six centre hits against the original aligned-field digest.")


def verify_corrected_source(target, expected):
    """Prove #2480 changed only the four displaced ranges and their enclosing end."""
    data = (target / "expected.ndjson").read_bytes()
    raw = next(row for row in traces(target / "expected.ndjson") if json.loads(row)["key"] == "discretionary")
    source = next(json.loads(row)["markdown"] for row in traces(target / "inputs.ndjson")
                  if json.loads(row)["key"] == "discretionary")
    frame = json.loads(raw)["layout"]["pages"][0]["frames"][0]
    corrected = lines(frame)
    assert len(corrected) == 8
    back = raw
    for i, (start, end) in enumerate(((156, 183), (183, 212), (212, 241), (241, 261)), 1):
        text, x, y = corrected[i + 3][:3]
        assert (x, y) == (start + i, end + i)
        assert text.rstrip(" ") == source[x:y].replace("\u200b", "")
        pair = f'["{text}",{x},{y},'.encode()
        assert back.count(pair) == 1
        back = back.replace(pair, f'["{text}",{start},{end},'.encode())
    assert back.count(b'"end":265,"lines":[["') == 1
    back = back.replace(b'"end":265,"lines":[["', b'"end":261,"lines":[["')
    assert data.count(raw) == 1
    old = data.replace(raw, back)
    assert digest(old) == expected, "changes outside the five source intervals in #2480"
    print("Verified four corrected lines and one paragraph against the unmodified greedy pin.")


def verify_corrected_cut(target, expected):
    """Reinsert the synthetic row to reproduce the entire original #2495 capture."""
    data = (target / "expected.ndjson").read_bytes()
    raw = next(row for row in traces(target / "expected.ndjson") if json.loads(row)["key"] == "narrow-justify")
    row = json.loads(raw)
    paragraph = row["layout"]["pages"][0]["frames"][1]["content"][1]
    placed = paragraph["lines"]
    if len(placed) != 6 or placed[0][:3] != ["through the small", 173, 190] or paragraph["box"]["height"] != 252:
        raise ValueError("unexpected receiving paragraph in #2496")
    paragraph["box"]["height"] += 42
    for line in placed:
        line[3]["y"] += 42
        line[4] += 42
    placed.insert(0, ["", 173, 173, {"x": 580, "y": 65, "width": 0, "height": 42}, 98.6, False])
    before = json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode()
    if data.count(raw) != 1 or digest(data.replace(raw, before)) != expected:
        raise ValueError("changes outside the single removed row and 42 px displacement in #2496")
    print("Verified the removed forced break and six displaced lines against the unmodified linked-frame pin.")


def verify_corrected_sinks(target, expected):
    """Undo only the empty trailing pages and the affected final paragraph in #2506."""
    path = target / "expected.ndjson"
    data = path.read_bytes()
    pending = {"opening-85", "lead-85"}
    pending.update(f"{p}-{n}" for p in ("space", "lead", "opening") for n in (168, 209, 297))
    for raw in traces(path):
        row = json.loads(raw)
        key = row["key"]
        if key not in pending:
            continue
        pending.remove(key)
        layout = row["layout"]
        pages = layout["pages"]
        tail = pages[-1]
        letter, = tail["initials"]
        note = layout["initialNotes"][-1]
        warning = layout["warnings"][-1]
        if (tail["flowInk"] != letter["first"] or letter["text"] != "A" or letter["first"][0][3]["y"] != 66
                or warning["pageIndex"] != tail["index"]
                or note != ["shortParagraph", "reserve", None, tail["index"], 397, 435]):
            raise ValueError(f"{key} must keep the last paragraph and reservation together")
        if key.endswith("-85"):
            pages.append({**tail, "index": len(pages), "pageLabel": str(len(pages) + 1), "initials": [], "flowInk": []})
        else:
            prev = pages[-2]
            last = prev["flowInk"][-1][3]
            shift = last["y"] + last["height"] - 66 + (17 if key.startswith("space-") else 0)
            for line in tail["flowInk"]:
                line[3]["y"] += shift
                line[4] += shift
            letter["first"] = tail["flowInk"]
            letter["baseline"] += shift
            prev["initials"].append(letter)
            prev["flowInk"].extend(tail["flowInk"])
            tail["initials"] = tail["flowInk"] = []
            warning["pageIndex"] -= 1
            note[3] -= 1
        before = json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode()
        data = data.replace(raw, before, 1)
    if pending or digest(data) != expected:
        raise ValueError("changes outside the eleven reserved paragraphs and their last pages in #2506")
    print("Verified eleven populated last pages against the unmodified sinks pin.")


def verify_corrected_initials(target, expected):
    """Check both repairs in #2505 and recover the original host bytes in memory."""
    path = target / "expected.ndjson"
    data = path.read_bytes()
    pending = {"columns", "no-next"}
    for raw in traces(path):
        row = json.loads(raw)
        key = row["key"]
        if key not in pending:
            continue
        pending.remove(key)
        layout = row["layout"]
        page = layout["pages"][0]
        frame = page["frames"][0]
        body = frame["content"]
        if key == "no-next":
            note = {"kind": "dropCap", "reason": "shortParagraph", "handling": "skip", "text": "A",
                    "sourceStart": 68, "sourceEnd": 69, "pageIndex": 0}
            restored = {"id": "cp0:body-c0", "type": "paragraph", "start": 68, "end": 69,
                        "box": {"x": 0, "y": 0, "width": 524, "height": 42},
                        "lines": [["A", 68, 69, {"x": 0, "y": 0, "width": 21.452, "height": 42}, 33.6, False]]}
            hits = [[level, restored["id"] + suffix, {"kind": "markdown", "start": 68, "end": 69}]
                    for level, suffix in (("text", "@0"), ("line", ":l0"), ("block", ""))]
            if (layout["warnings"] != [note] or layout["initialNotes"] != [["shortParagraph", "skip", None, 0, 68, 69]]
                    or body[1:] != [restored] or frame["rect"] != restored["box"] or body[0]["box"] != restored["box"]
                    or frame["center"][:3] != hits):
                raise ValueError("the single letter, its bounds, source or warning changed")
            del frame["center"][:3]
            body.pop()
            frame["rect"]["height"] = body[0]["box"]["height"] = 0
            layout["initialNotes"] = layout["warnings"] = []
        else:
            if (layout["warnings"] or layout["initialNotes"] or len(page["initials"]) != 1
                    or page["initials"][0]["x"] != 0):
                raise ValueError("the second column still claims the initial")
            cap = page["initials"][0]
            cap["x"] = 534
            second = [line[:5] for line in body[-1]["lines"]]
            page["initials"].append({**cap, "first": second})
            layout["warnings"] = [{"kind": "dropCap", "reason": "split", "text": "H" + second[0][0],
                                   "sourceStart": 68, "sourceEnd": 251, "pageIndex": 0}]
            layout["initialNotes"] = [["split", None, None, 0, 68, 251]]
        before = json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode()
        data = data.replace(raw, before, 1)
    if pending or digest(data) != expected:
        raise ValueError("changes outside the single-letter paragraph and duplicate initial in #2505")
    print("Verified the single letter and unique column initial against the original pin.")


def verify_corrected_exclusions(target, expected, receivers=False):
    """Undo the declared repairs. Keep the #2500 digest immutable."""
    path = target / "expected.ndjson"
    data = path.read_bytes()
    restored = {
        "thread": ("Without it, tomatoes and", 131, 155, 72, 206),
        "narrow-tail": ("Without it, tomatoes and", 131, 155, 206, 206),
        "repeated": ("lettuces would not grow in summer. A", 156, 192, 72, 248),
    }
    pending = receivers
    for raw in traces(path):
        row = json.loads(raw)
        key = row["key"]
        if pending and key == "right-tail":
            pending = False
            a, b = row["layout"]["pages"][0]["frames"][1]["content"][1]["lines"]
            if ([a[0], a[2], a[3]["x"], a[3]["width"]] != ["single canal can carry water", 221, 765, 327.744]
                    or [b[0], b[1], b[3]["x"], b[3]["width"]] != ["for many kilometres.", 222, 765, 250.656]):
                raise ValueError("the receiving frame failed to clear the picture in #2514")
            a[0], a[2], a[3]["x"], a[3]["width"] = "single canal can carry water for many", 230, 626, 443.74399999999997
            b[0], b[1], b[3]["x"], b[3]["width"] = "kilometres.", 231, 626, 134.656
            data = data.replace(raw, json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode())
            print("Verified both lines received beside the right-tail mask.")
            continue
        if key not in restored:
            continue
        text, start, end, x, y = restored.pop(key)
        frame = row["layout"]["pages"][0]["frames"][0]
        head = frame["content"][1]
        hit = frame["center"][2][2]
        placed = head["lines"]
        line = placed.pop()
        if (line[:3] != [text, start, end] or head["end"] != end or hit["end"] != end or line[4:] != [y + 33.6, False]
                or line[3] != {"x": x, "y": y, "width": 467.4879999999999 if key == "repeated" else 308.352, "height": 42}
                or head["box"]["height"] != y - 80 + 42):
            raise ValueError(f"{key} lost the last line of its sending frame")
        head["box"]["height"] -= 42
        hit["end"] = head["end"] = placed[-1][2]
        before = json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode()
        if data.count(raw) != 1:
            raise ValueError(f"{key} repeated in reference")
        data = data.replace(raw, before)
    if pending or restored or digest(data) != expected:
        raise ValueError("changes outside the declared #2501 and #2514 lines and their enclosing bounds")
    print("Verified three restored lines against the unmodified exclusion pin.")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--capture", type=Path)
    parser.add_argument("--declared-fonts", action="store_true", help="limit the Rust candidate to the document's declared font cascade")
    parser.add_argument("--corrected-sinks", action="store_true", help="require the eleven #2506 corrections in --sinks")
    parser.add_argument("--corrected-initials", action="store_true", help="require the two #2505 repairs in --initials")
    parser.add_argument("--corrected-columns", action="store_true", help="check the short-column correction in #2517")
    parser.add_argument("--corrected-receivers", action="store_true", help="check the overlap correction in #2514")
    parser.add_argument("--corrected-exclusions", action="store_true", help="require the three restored #2501 lines in --exclusions")
    parser.add_argument("--corrected-cut", action="store_true", help="require the exact #2496 cut correction in --links")
    parser.add_argument("--corrected-readings", action="store_true", help="check the upright #2529 tone in --ruby")
    parser.add_argument("--corrected-tabs", action="store_true", help="check the seven #2519 source intervals in --aligned")
    parser.add_argument("--corrected-source", action="store_true", help="require the exact #2480 source correction in --greedy")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--named",type=Path,help="independent host trace with the named font manifest")
    parser.add_argument("--face-dir",type=Path,help="directory of caller-owned font files for --named")
    group.add_argument("--bound", type=Path, help="additional host trace with explicit font substitutions")
    group.add_argument("--jumps", action="store_true", help="use named-page controls with explicit fonts")
    group.add_argument("--spacing", action="store_true", help="use list, quotation and spacing controls")
    group.add_argument("--columns", action="store_true", help="use named-frame column controls")
    group.add_argument("--caps", action="store_true", help="use small capitals, emphasis and case transforms")
    group.add_argument("--swatch", action="store_true", help="use inline swatch and placeholder controls")
    group.add_argument("--insets", action="store_true", help="use named paragraphs and cuts beside insets")
    group.add_argument("--spreads", action="store_true", help="compare facing pages and the gutter band")
    group.add_argument("--groupbox", action="store_true", help="check stack and row containing areas on single and facing pages")
    group.add_argument("--stacks", action="store_true", help="check available height and fixed box overflow in stacks")
    group.add_argument("--stackflow", action="store_true", help="check the continuation of stacked stories and attached answer spaces")
    group.add_argument("--templateflow", action="store_true", help="check receivers on explicit and default overflow templates")
    group.add_argument("--scalars", action="store_true", help="check supplementary words and cluster boundaries between unequal measures")
    group.add_argument("--greedy", action="store_true", help="compare verbatim wrap separators and the original source ranges")
    group.add_argument("--framelists", action="store_true", help="check local list styles and the placement of markers in each frame")
    group.add_argument("--tasks", action="store_true", help="check authored and drawn task markers inside and outside named frames")
    group.add_argument("--listflow", action="store_true", help="check list styles and box labels at a template boundary")
    group.add_argument("--modular", action="store_true", help="use repeated and nested module controls")
    group.add_argument("--cells", action="store_true", help="use repeated grid caption and anchor controls")
    group.add_argument("--cards", action="store_true", help="use repeated grids with nested captions")
    group.add_argument("--foldflow", action="store_true", help="continue stories from an opening spread onto another template")
    group.add_argument("--pagemarks", action="store_true", help="compare printed continuation labels and measured lines")
    group.add_argument("--terminal", action="store_true", help="check the final transfer, residual frames and continuation warnings")
    group.add_argument("--refit", action="store_true", help="check repeated grid fitting across differently sized instances")
    group.add_argument("--inherit", action="store_true", help="resolve inherited box declarations on slots and nested callouts")
    group.add_argument("--contents", action="store_true", help="measure native contents and page references in named frames and body flow")
    group.add_argument("--links", action="store_true", help="compare linked slots with equal, wider and narrower measures")
    group.add_argument("--sideways", action="store_true", help="compare word and cell setting of vertical paragraphs")
    group.add_argument("--exclusions", action="store_true", help="measure line boxes and source ranges around pushing frames")
    group.add_argument("--catalog", action="store_true", help="partial resource declarations and localized implicit types")
    group.add_argument("--labels", action="store_true", help="resource type counters and printed caption prefixes")
    group.add_argument("--tall", action="store_true", help="separate page and frame constraints on tall pictures")
    group.add_argument("--peers", action="store_true", help="picture scaling requested by neighbouring frames")
    group.add_argument("--pictures", action="store_true", help="separate picture fitting, captions and overset")
    group.add_argument("--obstructed", action="store_true", help="forced lines and emergency word breaks at partial measures")
    group.add_argument("--ribbons", action="store_true", help="compare frame tabs, titles and body insets")
    group.add_argument("--autosize", action="store_true", help="compare automatic height and anchors after fitting")
    group.add_argument("--ribbonfit", action="store_true", help="compare fitted titles, body and tab placement and initial punctuation")
    group.add_argument("--initials", action="store_true", help="compare raised and sunk initials, their lead-ins and original source")
    group.add_argument("--sinks", action="store_true", help="check paragraph openings across ordinary page boundaries")
    group.add_argument("--symbols", action="store_true", help="compare named symbol families with implicit coverage")
    group.add_argument("--threadwrap", action="store_true", help="linked and repeated story exclusions")
    group.add_argument("--splitwrap", action="store_true", help="split paragraphs at a receiver exclusion")
    group.add_argument("--journal", action="store_true", help="titles and local paragraph measures in three languages")
    group.add_argument("--storyend", action="store_true", help="source cuts before empty receivers")
    group.add_argument("--snakes", action="store_true", help="intermediate pages in a threaded multi-column article")
    group.add_argument("--aligned", action="store_true", help="tabbed fields and leaders in printed lines")
    group.add_argument("--ruby", action="store_true", help="compare annotated bases using verified Japanese faces")
    group.add_argument("--axes", action="store_true", help="use mirrored and vertical frame controls")
    group.add_argument("--figures", action="store_true", help="use chapter wording and figure style controls")
    parser.add_argument("--measure", action="store_true", help="time selected authored cases")
    parser.add_argument("--authored", action="store_true", help="require all 23 authored jump controls")
    parser.add_argument("--placed", action="store_true", help="require the first 25 placements in the pinned input order")
    parser.add_argument("--read", action="store_true", help="read a captured trace as the second argument")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="append", default=[], help="require a specific case key")
    parser.add_argument("--only", action="append", default=[], help="run one verified case key (repeatable)")
    opt = parser.parse_args()
    named_faces = bool(opt.named or opt.ruby)
    if named_faces and not (opt.face_dir or opt.read):
        parser.error("this suite needs --face-dir unless reading an existing capture")
    if opt.face_dir and not named_faces:
        parser.error("--face-dir needs --named or --ruby")
    if opt.only and (opt.measure or opt.placed or opt.authored):
        parser.error("--only cannot select a subset of a benchmark or acceptance suite")
    if opt.corrected_readings and not opt.ruby:
        parser.error("--corrected-readings needs --ruby")
    if opt.corrected_tabs and not opt.aligned:
        parser.error("--corrected-tabs needs --aligned")
    if opt.corrected_sinks and not opt.sinks:
        parser.error("--corrected-sinks needs --sinks")
    if opt.corrected_initials and not opt.initials:
        parser.error("--corrected-initials needs --initials")
    if opt.corrected_columns and not (opt.snakes or opt.bound or opt.named):
        parser.error("--corrected-columns needs --snakes, --bound or --named")
    if opt.corrected_receivers and not (opt.threadwrap or opt.splitwrap or opt.corrected_exclusions):
        parser.error("--corrected-receivers needs --threadwrap, --splitwrap or --corrected-exclusions")
    if opt.corrected_exclusions and not opt.exclusions:
        parser.error("--corrected-exclusions needs --exclusions")
    if opt.corrected_cut and not opt.links:
        parser.error("--corrected-cut needs --links")
    if opt.corrected_source and not opt.greedy:
        parser.error("--corrected-source needs --greedy")
    if opt.authored and not opt.jumps:
        parser.error("--authored needs --jumps")
    suite = next((name for name in (*TIMED, "axes") if getattr(opt, name)), None)
    if opt.measure and not (opt.named or suite in TIMED):
        parser.error("--measure needs --named or a timed control (" + ", ".join(TIMED) + ")")
    if not suite:
        verify(opt.out, opt.out.name)
    target = opt.out
    command = [opt.binary]
    if opt.declared_fonts:
        command.append("--declared-fonts")
    if opt.bound or opt.named or suite:
        target = opt.bound or opt.named or opt.out
        pinned = (suite or ("named" if opt.named else "bound")) + ".sha256"
        for line in (BASE / pinned).read_text().splitlines():
            expected, file = line.split()
            if opt.corrected_columns and file == "expected.ndjson":
                from short_columns import compare as check_columns
                check_columns(pinned.removesuffix(".sha256"), target, expected)
            elif opt.corrected_columns and opt.named and file == "coverage.ndjson":
                from short_columns import coverage
                coverage(target, expected)
            elif opt.corrected_receivers and not opt.exclusions and file == "expected.ndjson":
                from receivers import compare as check_receivers
                check_receivers(suite, target, True)
            elif opt.corrected_sinks and file == "expected.ndjson":
                verify_corrected_sinks(target, expected)
            elif opt.corrected_initials and file == "expected.ndjson":
                verify_corrected_initials(target, expected)
            elif opt.corrected_exclusions and file == "expected.ndjson":
                verify_corrected_exclusions(target, expected, opt.corrected_receivers)
            elif opt.corrected_cut and file == "expected.ndjson":
                verify_corrected_cut(target, expected)
            elif opt.corrected_readings and file == "annotations.ndjson":
                from ruby_tone import verify_tone
                verify_tone(target, expected)
            elif opt.corrected_tabs and file == "expected.ndjson":
                verify_wrapped_tabs(target, expected)
            elif opt.corrected_source and file == "expected.ndjson":
                verify_corrected_source(target, expected)
            else:
                if digest((target / file).read_bytes()) != expected:
                    raise ValueError(f"{file} differs from {pinned}")
        if named_faces:
            import named
            profile = named.manifest(target)
            command.append("--named")
            if opt.ruby:
                command.append("--readings")
        else:
            command.extend(["--aliases", Path(__file__).with_name("bound-families.json")])
        if opt.initials or opt.sinks or opt.symbols:
            command.append("--initials")
        if opt.contents:
            command.append("--contents")
        if opt.ribbons or opt.ribbonfit or opt.autosize:
            command.append("--ribbons")
        if opt.aligned:
            command.append("--aligned")
        if opt.framelists or opt.tasks or opt.listflow:
            command.append("--markers")
        if opt.measure:
            command.append("--jumps")
    reference = list(map(json.loads, traces(target / "expected.ndjson")))
    if opt.authored:
        assert len(reference) == 25 and [r["key"] for r in reference[-2:]] == ["idml-reference-0", "idml-book-flow-0"]
        opt.require.extend(row["key"] for row in reference[:23])
    if opt.placed:
        assert len(reference) == 61 and reference[24]["key"] == "school-en"
        opt.require.extend(row["key"] for row in reference[:25])
    reference, source = select_cases(reference, opt.out / "inputs.ndjson", opt.only)
    cases = TIMED.copy()
    if opt.named:
        suite = "named"
        cases[suite] = json.loads(profile)["timed"]
    if opt.read:
        data = opt.binary.read_bytes()
    else:
        if opt.measure and not opt.jumps:
            # The original release probe uses the case key solely to
            # select timing slots. Keep every input to open() unchanged.
            aliases = ("short", "split", "double", "later", "idml-book-flow-0")
            slots = dict(zip(cases[suite], aliases[:len(cases[suite])], strict=True))
            # A control can itself have a probe timing key ("short"
            # exercises a short hex swatch). Escape the key in transit.
            for k in aliases:
                if any(row["key"] == k for row in reference) and k not in slots:
                    alias = "untimed-" + k
                    assert not any(row["key"] == alias for row in reference)
                    slots[k] = alias
            source = b"".join(row.replace(json.dumps(key).encode(), json.dumps(slots[key]).encode(), 1) + b"\n"
                              if (key := json.loads(row)["key"]) in slots else row + b"\n"
                              for row in traces(opt.out / "inputs.ndjson"))
        if named_faces:
            verified = named.verified_input(profile, opt.face_dir)
            verified.extend(source)
            source = verified
        data = subprocess.check_output(command, input=source, env={"PATH": ""})
        if opt.measure and not opt.jumps:
            names = {name: key for key, name in slots.items()}
            rows = []
            for row in map(json.loads, data.split(b"\n")[:-1]):
                row["key"] = names.get(row["key"], row["key"])
                rows.append(json.dumps(row, separators=(",", ":"), ensure_ascii=False).encode() + b"\n")
            data = b"".join(rows)
    if opt.capture:
        with opt.capture.open("xb") as file:
            file.write(data)
    failed = []
    counts = Counter()
    seen = set()
    matched = []
    for ref, row in zip(reference, data.split(b"\n")[:-1], strict=True):
        candidate = json.loads(row)
        name = ref["key"]
        assert name == candidate["key"]
        seen.add(name)
        if opt.measure and name in cases[suite]:
            for field in ("times", "allocations", "bytes"):
                samples = sorted(candidate[field]["compose"])
                assert len(samples) == 101
                print(name, field, *(samples[i] for i in [50, 95, 99]))
        expected = ref["layout"]
        actual = candidate["layout"]
        start = len(failed)

        def compare(check, where, a, b):
            counts[check] += 1
            delta = difference(a, b)
            if delta:
                p, left, right = delta
                failed.append([name, check, where + p, left, right])
                counts["miss." + check] += 1

        def compare_markers(where, left, right):
            for i, key in enumerate(("text", "left", "center", "color", "size", "depth", "box")):
                compare("marker." + key, where, [m[i] for m in left], [m[i] for m in right])

        pages = actual.get("pages", [])
        compare("open", "", None, actual.get("error"))
        compare("converged", "", True, actual.get("converged"))
        if opt.terminal:
            fields = ("pageIndex", "sourceStart", "sourceEnd")
            for kind in ("frameOverflow", "frameContinuationLimit"):
                compare("warning." + kind, "", [[w.get(key) for key in fields] for w in expected["warnings"]
                        if w["kind"] == kind], actual.get(kind, []))
        if opt.aligned:
            compare("tabs.vertical", "", expected["tabNotes"], actual.get("tabNotes", []))
        if opt.jumps:
            missing = "continueTargetMissing"
            compare("jump.missing", "", sum(1 for w in expected["warnings"] if w["kind"] == missing),
                    actual.get("diagnostics", []).count(missing))
        if opt.initials or opt.sinks or opt.symbols:
            compare("initial.notes", "", expected["initialNotes"], actual.get("initialNotes", []))
        compare("length", "", len(expected["pages"]), len(pages))
        for i, page in enumerate(expected["pages"]):
            at = f"/pages/{i}"
            got = pages[i] if i < len(pages) else {}
            for key in ["index", "width", "height", "contentArea", "pageLabel", "template", "fenceIndex"]:
                compare(key, at, page.get(key), got.get(key))
            compare("names", at, [f["name"] for f in page.get("frames", [])],
                    [f["name"] for f in got.get("frames", [])])
            if opt.initials or opt.sinks or opt.symbols:
                caps = page["initials"]
                placed = got.get("initials", [])
                compare("initial.count", at, len(caps), len(placed))
                for n, cap in enumerate(caps):
                    item = placed[n] if n < len(placed) else {}
                    path = f"{at}/initials/{n}"
                    for field in ("text", "size", "width", "x", "baseline", "lines", "sink",
                                  "start", "end", "plain", "word", "rest", "hanging"):
                        compare("initial." + field, path, cap.get(field), item.get(field))
                    for col, field in enumerate(("breaks", "start", "end", "ink", "baseline")):
                        compare("beside." + field, path, [l[col] for l in cap["first"]],
                                [l[col] for l in item.get("first", [])])
            if opt.sinks:
                for col, field in enumerate(("breaks", "start", "end", "ink", "baseline")):
                    compare("flow." + field, at, [l[col] for l in page["flowInk"]],
                            [l[col] for l in got.get("flowInk", [])])
            if opt.contents:
                rows = page["contents"]
                placed = got.get("contents", [])
                compare("toc.count", at, len(rows), len(placed))
                for n, entry in enumerate(rows):
                    item = placed[n] if n < len(placed) else {}
                    path = f"{at}/contents/{n}"
                    for field in ("role", "start", "end", "page", "heading", "number", "title", "marker", "leaders"):
                        compare("toc." + field, path, entry.get(field), item.get(field))
                    for col, field in enumerate(("breaks", "start", "end", "ink", "baseline")):
                        compare("row." + field, path, [l[col] for l in entry["lines"]],
                                [l[col] for l in item.get("lines", [])])
            if "template" not in page:
                if opt.tasks:
                    compare_markers(at, page["markers"], got.get("markers", []))
                    for column, key in enumerate(("breaks", "start", "end", "ink", "baseline")):
                        compare("body." + key, at, [l[column] for l in page["body"]],
                                [l[column] for l in got.get("body", [])])
                continue
            for key in ["role", "attrs", "attrSources", "configPath", "sourceStart", "sourceEnd", "paint", "read"]:
                compare("page." + key, at, page.get(key), got.get(key))
            if opt.modular or opt.terminal or opt.refit:
                modules = page.get("modules", [])
                placed = got.get("modules", [])
                compare("modules", at, [m["name"] for m in modules], [m["name"] for m in placed])
                by_id = {m["name"]: m for m in placed}
                for module in modules:
                    match = by_id.get(module["name"], {})
                    for key in ["template", "configPath", "rect", "attrs", "attrSources"]:
                        compare("module." + key, at + "/" + module["name"], module.get(key), match.get(key))
            if opt.spreads:
                for key in ["facing", "clip"]:
                    compare("page." + key, at, page.get(key), got.get(key))
            by_name = {f["name"]: f for f in got.get("frames", [])}
            for frame in page["frames"]:
                path = at + "/" + frame["name"]
                raw = by_name.get(frame["name"], {})
                for key in ["id", "rect", "layer", "rotate", "scale", "overflowPx", "configPath", "styleId",
                            "sourceStart", "sourceEnd", "continuedFrom", "continuesTo"]:
                    compare("frame." + key, path, frame.get(key), raw.get(key))
                if opt.aligned:
                    fields = frame["fields"]
                    placed = raw.get("fields", [])
                    compare("tabs.count", path, len(fields), len(placed))
                    for j, field in enumerate(fields):
                        hit = placed[j] if j < len(placed) else {}
                        for label in ("row", "x", "end", "at", "align", "leader"):
                            compare("tabs." + label, f"{path}/tab/{j}", field.get(label), hit.get(label))
                if opt.ribbons or opt.ribbonfit or opt.autosize:
                    want = frame["furniture"]
                    have = raw.get("furniture", {})
                    compare("panel.tab", path, want["tab"], have.get("tab"))
                    for part in ("label", "title"):
                        for col, field in enumerate(("text", "x", "width", "baseline")):
                            compare(part + "." + field, path, [l[col] for l in want[part]],
                                    [l[col] for l in have.get(part, [])])
                if opt.pagemarks:
                    for col, field in enumerate(("text", "x", "y", "width", "baseline")):
                        compare("mark." + field, path,
                                [m[col] for m in frame["marks"]], [m[col] for m in raw.get("marks", [])])
                if opt.spreads:
                    compare("frame.replica", path, frame.get("replica"), raw.get("replica"))
                if opt.tasks or opt.framelists or opt.listflow:
                    compare_markers(path, frame["markers"], raw.get("markers", []))
                a = lines(frame)
                b = lines(raw) if raw else []
                for key, project in [("breaks", lambda x: x[0]), ("ranges", lambda x: x[1:3]),
                                     ("ink", lambda x: x[3]), ("baseline", lambda x: x[4]),
                                     ("hyphens", lambda x: x[5])]:
                    compare("line." + key, path, list(map(project, a)), list(map(project, b)) if raw else None)
        counts["cases"] += 1
        if len(failed) == start:
            matched.append(name)
    assert set(opt.require) <= seen
    for name in sorted(counts):
        if not name.startswith("miss."):
            print(name, counts[name] - counts["miss." + name], "/", counts[name])
    print("Fully matched projections", len(matched), "/", len(reference))
    report = {"counts": counts, "matched": matched, "differences": failed}
    if named_faces:
        rows = [json.loads(row) for row in data.split(b"\n") if row]
        report["coverage"] = named.inventory(profile, rows)
        if opt.ruby:
            import reading_ink
            report["readings"] = reading_ink.audit(target, rows)
    if opt.report:
        with opt.report.open("x") as file:
            json.dump(report, file, ensure_ascii=False)
    problems = failed if not opt.require else [x for x in failed if x[0] in opt.require]
    for key, check, path, a, b in problems[:12]:
        print(key[-49:], check, path, str(a)[:55], "/", str(b)[:55])
    if opt.ruby:
        for error in report["readings"]["differences"][:12]:
            print("Reading", error)
    if problems or opt.ruby and report["readings"]["differences"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
