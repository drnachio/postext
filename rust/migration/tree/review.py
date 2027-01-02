#!/usr/bin/env python3
"""Review the chapter comparison without writing to the original run.

    review.py shape WORK
    review.py match WORK FRESH NATIVE CACHE [--commit-mono DIRECTORY]
    review.py check WORK MATCH [--against APPROVED.json]

WORK is a complete tree/public.py run. The separate MATCH run sets five of
the same inputs with identical supplementary faces in both engines. Check
writes a report to stdout. Only an explicit --against checks the reviewed
differences as well as the text, line counts and pagination.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import public

HERE = Path(__file__).resolve().parent
SPEC = json.loads((HERE / "review-faces.json").read_text(encoding="utf-8"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def identity(value):
    return digest(json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode())


def require(test, message):
    if not test:
        raise ValueError(message)


def verify(path, expected):
    require(digest(path.read_bytes()) == expected, f"Unexpected font bytes in {path}")


def prepare_fonts(cache, mono, output):
    faces = []
    for spec in SPEC["faces"]:
        face = dict(spec)
        path = cache / face["file"]
        if "woff2Sha256" in face:
            path = (mono or path.parent) / path.name
            encoded = path.with_suffix(".woff2")
            compressed = face.pop("woff2Sha256")
            source = face.pop("source")
            if not path.exists():
                require(encoded.exists(), f"Provide {encoded} from {source}")
                verify(encoded, compressed)
                from fontTools.ttLib import TTFont
                path = output / path.name
                with TTFont(encoded, recalcTimestamp=False) as font:
                    font.flavor = None
                    font.save(path)
        verify(path, face.pop("sha256"))
        face["file"] = str(path.resolve())
        faces.append(face)
    file = output / "faces.json"
    file.write_text(json.dumps(faces, indent=2) + "\n", encoding="utf-8")
    return file


def check_fonts(work):
    faces = json.loads((work / "faces.json").read_text(encoding="utf-8"))
    require(len(faces) == len(SPEC["faces"]), "Wrong number of supplementary faces")
    for face, spec in zip(faces, SPEC["faces"]):
        expected = {k: v for k, v in spec.items() if k not in ("file", "sha256", "woff2Sha256", "source")}
        path = Path(face.pop("file"))
        require(face == expected, f"Unexpected face settings for {path}")
        verify(path, spec["sha256"])


def match(args):
    """Use a fresh destination even if a previous comparison stopped part way."""
    work = args.work.resolve(strict=True)
    count = public.parts(work)
    selected = {}
    for line in public.lines(work, "in", count):
        key = json.loads(line)["key"]
        if key in SPEC["chapters"]:
            selected[key] = line
    require(sorted(selected) == SPEC["chapters"], "The original run lacks review chapters")
    output = args.match.resolve()
    output.mkdir(parents=True)
    fonts = prepare_fonts(args.cache, args.commit_mono, output)
    data = "".join(line.rstrip("\n") + "\n" for line in selected.values())
    (output / "all.jsonl").write_text(data, encoding="utf-8")
    given = output / "in.0.jsonl"
    given.write_text(data, encoding="utf-8")
    env = dict(os.environ, POSTEXT_BOOK_FACES=str(fonts), JOBS="1")
    # These are already the inputs used by the original reference, including
    # any music prepared during recording. Do not fetch or regenerate it.
    subprocess.run(["node", HERE / "reference.mjs", given, output / "ref.0.jsonl"], env=env, check=True)
    subprocess.run([sys.executable, "-B", HERE / "public.py", "run", output,
                    args.native.resolve(strict=True)], env=env, check=True)


def lines(node, parent=None):
    """Read each line once, including running text, floats, table cells and frames."""
    if isinstance(node, list):
        for child in node:
            yield from lines(child, parent)
    elif isinstance(node, dict):
        if parent in ("lines", "rows", "cellLines") and isinstance(node.get("text"), str):
            yield node["text"]
        else:
            for field in sorted(node):
                if field not in ("segments", "glyphs") and isinstance(node[field], (dict, list)):
                    yield from lines(node[field], field)


def without_blank_headers(page):
    header = page.get("header") or {}
    kept = [block for block in header.get("blocks", [])
            if block.get("kind") != "text" or any(line["text"] for line in block.get("lines", []))]
    return {**page, "header": {**header, "blocks": kept}}


def check_design(key, page, a, b, before, after):
    """Check the four overlays that compare.py orders or trims before comparison."""
    if key.startswith("activity-book-growing-boxes/") and page == 4:
        # Only the decorative continuation moves past the authored label in
        # storage. The visual order is title first in both engines.
        overlays = [p["floats"][10]["designOverlay"] for p in (a, b)]
        pairs = []
        for overlay in overlays:
            label, = (x for x in overlay["blocks"] if x.get("attr") == "label")
            footer, = (x for x in overlay["blocks"] if x.get("artifact") and x.get("lines"))
            require(label["bbox"]["y"] + label["bbox"]["height"] < footer["bbox"]["y"],
                    f"{key} continuation above or overlapping the title")
            require(not label.get("artifact"), f"{key} title marked decorative")
            pairs.append((list(lines(label)), list(lines(footer))))
        require(pairs[0] == pairs[1], f"{key} changed title or continuation")
        label, footer = pairs[0]
        if list(lines(overlays[0])) == footer + label and list(lines(overlays[1])) == label + footer:
            changed = [i for i, (x, y) in enumerate(zip(before, after)) if x != y]
            if len(changed) == 2 and changed[1] == changed[0] + 1:
                cut = changed[0]
                if before[cut:cut+2] == footer + label and after[cut:cut+2] == label + footer:
                    return "continuationPaintOrder"
    if key == "living-newspaper-video-loops/en/living-newspaper-video-loops.postext#0" and page == 2:
        titles = [p["columns"][3]["blocks"][4]["designOverlay"]["blocks"][2] for p in (a, b)]
        head, tail = "Harbour line: what you need to", "know"
        if all(x["attr"] == "title" and x["sourceText"] == head + " " + tail for x in titles):
            if (list(lines(titles[0])) == [head + " ", tail] and list(lines(titles[1])) == [head, tail]
                    and [(x, y) for x, y in zip(before, after) if x != y] == [(head + " ", head)]):
                return "titleSpaceAtWrap"
    raise ValueError(f"{key} page {page} changed text")


def check_text(key, ref, new):
    """Check every raw page and list even differences hidden by the tree comparison."""
    left, right = ref["pages"], new["pages"]
    require(len(left) == len(right), f"{key} changed page count")
    changes, notes = [], []
    total, new_total = 0, 0
    letters = []
    for page, (a, b) in enumerate(zip(left, right), start=1):
        before, after = list(lines(a)), list(lines(b))
        total += len(before)
        new_total += len(after)
        letters.append("".join(before))
        if before == after:
            continue
        if len(before) != len(after):
            require(len(before) == len(after) + 1 and list(lines(without_blank_headers(a))) == after
                    and "".join(before) == "".join(after), f"{key} page {page} changed line count")
            cause = "emptyRunningHead"
        elif "".join(before) != "".join(after):
            cause = check_design(key, page, a, b, before, after)
        else:
            changes.extend([page, i] for i, (x, y) in enumerate(zip(before, after), 1) if x != y)
            cause = "lineBreak"
        notes.append(dict(page=page, kind=cause, rawSHA256=identity([before, after])))
    return dict(pages=len(left), lines=total, nativeLines=new_total, changedLines=changes,
                textSHA256=identity(letters), pageChanges=notes)


def read_run(work):
    """Recompute every verdict from the input and both trees, ignoring report.json."""
    count = public.parts(work)
    require(count, f"No recording in {work}")
    records = (public.lines(work, name, count) for name in ("in", "ref", "new"))
    for source, ref, new in zip(*records, strict=True):
        case = json.loads(source)
        key = case["key"]
        _, status, _ = public.verdict((key, ref, new))
        require(status in ("equal", "sameLook", "different"), f"{key} refused")
        yield key, case, status, ref, new


def check(args):
    check_fonts(args.match)
    paired = {}
    for key, case, kind, ref, new in read_run(args.match):
        paired[key] = (identity(case), kind, ref, new)
    require(sorted(paired) == SPEC["chapters"], "Supplementary run is incomplete or has extra cases")
    results, page_changes = {}, {}
    original, matched = Counter(), Counter()
    inputs, content = {}, {}
    totals = Counter()
    for key, case, status, ref, new in read_run(args.work):
        inputs[key] = identity(case)
        original[status] += 1
        kind = status
        if key in paired:
            expected, kind, ref, new = paired.pop(key)
            require(expected == inputs[key], f"{key} changed input for the supplementary run")
        matched[kind] += 1
        a, b = json.loads(ref)["tree"], json.loads(new)["tree"]
        review = check_text(key, a, b)
        content[key] = review["textSHA256"]
        if notes := review.pop("pageChanges"):
            page_changes[key] = notes
        for field in ("pages", "lines", "nativeLines"):
            totals[field] += review[field]
        if status == "equal" and key not in SPEC["chapters"] and not review["changedLines"]:
            continue
        # differences() normalises its arguments in place. Inspect the literal
        # page text first and retain the original findings separately.
        fields, _ = public.rules().differences(a, b, key)
        results[key] = {**review, "original": status, "reviewed": kind,
                        "differences": len(fields), "differenceSHA256": identity(fields)}
    require(not paired, "The original comparison lacks a supplementary case")
    require(len(inputs) == 630, f"Expected 630 published chapters, found {len(inputs)}")
    return {"chapters": len(inputs), "keysSHA256": identity(sorted(inputs)), "inputSHA256": identity(inputs),
            "facesSHA256": identity(SPEC), "textSHA256": identity(content), **totals,
            "original": original, "withMatchedFonts": matched, "review": results, "pageChanges": page_changes}


def check_shaping(work):
    """Compare the original and native advances with the HarfBuzz command independently."""
    fonts = Path(os.environ["POSTEXT_NAMED_FONTS"]) / "public"
    korean = fonts / "noto-serif-kr/400-normal.ttf"
    plex = fonts / "ibm-plex-sans/400-normal.ttf"
    verify(korean, "659a979987ffbf8987fa4e4ce26a3bdcdb37873f492d414fb858e13a58abea7c")
    verify(plex, "6dbe082463cf749cfa057d45c3048c90f4df031496498e5b5bdfd0b6babb9d16")

    def hb(face, px, language, text):
        output = subprocess.check_output(["hb-shape", "-O", "json", "--font-size=1000000",
                                          "--language=" + language, face, text])
        return sum(g["ax"] for g in json.loads(output)) * px / 1e6

    def close(a, b, text):
        require(abs(a - b) < 0.00001, f"{text} measured {a}, expected {b}")

    def width(row, *words):
        items = row["segments"]
        starts = [i for i, item in enumerate(items) if item["text"] == words[0]]
        require(len(starts) == 1, f"Expected a single {words[0]!r} run in {row['text']!r}")
        start, = starts
        span = items[start:start + len(words)]
        require(tuple(item["text"] for item in span) == words, f"Unexpected segments in {words}")
        return sum(item["width"] for item in span)

    kr, article = "korean-essay-word-breaks", "clinical-paper-line-edges"
    keys = {f"{recipe}/{lang}/{recipe}.postext#0" for recipe in (kr, article) for lang in ("en", "es")}
    parts = public.parts(work)
    inputs = (public.lines(work, name, parts) for name in ("in", "ref", "new"))
    for source, ref, new in zip(*inputs, strict=True):
        case = json.loads(source)
        key = case["key"]
        if key not in keys:
            continue
        keys.remove(key)
        lang = case["config"]["locale"]
        recipe, edition, _ = key.split("/")
        if recipe == kr:
            require(lang == "ko", f"{key} lost Korean shaping")
            face, px = korean, 125 / 6
            column, block, index = 0, 0, 1
            pairs = [("‘사’", "와"), ("‘람’", "으로")]
        else:
            face, px = plex, 16.25
            column, block, index = 1, (12 if edition == "en" else 14), 0
            pairs = [("…", "adults\xa0first\xa0/" if edition == "en" else "Con\xa0CP+\xa0/")]
        old_tree, new_tree = json.loads(ref), json.loads(new)
        rows = []
        for tree in (old_tree, new_tree):
            require(tree["key"] == key, f"{key} changed chapter order")
            rows.append(tree["tree"]["pages"][2]["columns"][column]["blocks"][block]["lines"][index])
        old, native = rows
        require(old["text"] == native["text"] and old["sourceStart"] == native["sourceStart"],
                f"{key} expected the same source line")
        for first, last in pairs:
            text = first + last
            original, current = width(old, first, last), width(native, text)
            if recipe == kr:
                close(original, hb(face, px, edition, text), text)
                close(current, hb(face, px, lang, first) + hb(face, px, lang, last), text)
            else:
                close(original, hb(face, px, lang, first) + hb(face, px, lang, last), text)
            close(current, hb(face, px, lang, text), text)
            print(f"{key} {text!r} 1.x {original:.6f} px, Rust and HarfBuzz {current:.6f} px")
        if recipe == kr:
            # A legal cut before an opening parenthesis can change the
            # grouping around it. Check the whole word including any
            # particle, independent of how each piece was measured.
            for page, block, index, runs in (
                (0, 6, 1, ("로스", "(John")),
                (1, 0, 1, ("『독립신문』", "(獨立新聞)", "은")),
                (1, 2, 2, ("맞춤법」", "(1988)도")),
                (1, 3, 2, ("‘헌법", "(憲法)", "은’")),
            ):
                old, row = (tree["tree"]["pages"][page]["columns"][0]["blocks"][block]["lines"][index]
                            for tree in (old_tree, new_tree))
                text = "".join(runs)
                require(all(row[f] == old[f] for f in ("text", "sourceStart", "sourceEnd")),
                        f"{key} changed source line for {text!r}")
                # All these runs are internal to a line, with one
                # tracking interval per character when justified.
                current = width(row, *runs) - len(text) * row.get("letterSpacing", 0)
                close(current, hb(face, px, lang, text), text)
                print(f"{key} {text!r} Rust and HarfBuzz {current:.6f} px before tracking")
    require(not keys, f"Missing shaping cases {sorted(keys)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("shape").add_argument("work", type=Path)
    for name in ("match", "check"):
        cmd = sub.add_parser(name)
        cmd.add_argument("work", type=Path)
        cmd.add_argument("match", type=Path)
        if name == "match":
            cmd.add_argument("native", type=Path)
            cmd.add_argument("cache", type=Path)
            cmd.add_argument("--commit-mono", type=Path)
        else:
            cmd.add_argument("--against", type=Path)
    args = parser.parse_args()
    if args.action == "shape":
        check_shaping(args.work)
        return
    if args.action == "match":
        match(args)
        return
    report = check(args)
    print(json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2))
    if args.against:
        approved = json.loads(args.against.read_text(encoding="utf-8"))
        if report != approved:
            old, new = approved["review"], report["review"]
            for key in sorted(old.keys() | new.keys()):
                if old.get(key) != new.get(key):
                    print(f"Review {key}", file=sys.stderr)
            raise SystemExit("Results differ from the reviewed set")


if __name__ == "__main__":
    main()
