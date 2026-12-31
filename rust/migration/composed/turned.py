#!/usr/bin/env python3
"""Compare the heights of turned frames with the source checkout of 1.x.

    python3 -B turned.py WORK PATH_TO_DOCUMENT_TREE [--edits]

Use the same pinned faces and POSTEXT_LETTER_DIST as tree/public.py.
WORK must be new. Keep all the inputs and both outputs for inspection.
"""
import argparse
from itertools import product
import json
import os
from pathlib import Path
import subprocess
import sys

TREE = Path(__file__).resolve().parents[1] / "tree"
sys.path.insert(0, str(TREE))
import public  # noqa: E402

FIRST = "First words."
SECOND = FIRST + "\n\nSecond."
BREAK = FIRST + "\n\n:::columnbreak\n\nSecond."
LONG = "The river rises in the hills and runs down to the sea. "


def px(x):
    return dict(unit="px", value=x)


def story(width, body=FIRST, columns=1, ceiling=None, *, anchor=None, writing="vertical-rl", page=False, kind=None):
    f = dict(name="a", width=px(width), height="auto", columns=columns, columnGap=px(20),
             placement=dict(anchor=dict(to="trim", edge="top-left"), offset=dict(x=px(50), y=px(20))),
             writingMode=writing, fit=dict(minScale=0.6))
    layout = dict(layoutType="single")
    if page:
        layout["writingMode"] = "vertical-rl"
    frames = [f]
    config = dict(page=dict(sizePreset="custom", width=px(1200), height=px(1700), dpi=96),
                  layout=layout, pageTemplates=[dict(id="p", frames=frames)],
                  bodyText=dict(fontFamily="EB Garamond", fontSize=px(32), lineHeight=px(40),
                                firstLineIndent=px(0), textAlign="left", hyphenation=dict(enabled=False)))
    if ceiling:
        f["maxHeight"] = px(ceiling)
    attrs = ""
    if kind == "title":
        config["calloutStyles"] = [dict(
            id="again", padding={edge: px(4) for edge in ("left", "top", "bottom", "right")},
            body=dict(fontFamily="EB Garamond", fontSize=px(32), lineHeight=px(40)),
            title="Speech", repeatTitle=True, continuesMarkerEnabled=True,
            titleStyle=dict(fontFamily="EB Garamond", fontWeight=400, fontSize=px(24), lineHeight=px(27)))]
        f["style"] = "again"
        attrs = ' title="Several words of a long title"'
    if kind == "min":
        f["minHeight"] = px(210)
    if kind == "locked":
        f["fit"]["shrinkText"] = False
    if kind == "continue":
        f["fit"]["preferContinue"] = False
        f["overflow"] = dict(continueIn="next-page", fromMark="From {page}", mark="To {page}")
    source = "::::page{template=p}\n:::frame{slot=a" + attrs + "}\n" + body + "\n:::\n"
    if anchor:
        frames.append(dict(name="b", width=px(188), height=px(110), placement=dict(
            anchor=dict(to="#a", edge=anchor), offset=dict(x=px(0), y=px(8)))))
        source += "\n:::frame{slot=b}\nAfter.\n:::\n"
    return dict(markdown=source + "::::\n", config=config, resources=[])


def examples():
    yield story(37)
    yield story(32, "A.")
    yield story(75, SECOND)
    yield story(37, ceiling=500)
    for width, n, ceiling in [(75, 2, 400), (75, 3, 500), (80, 3, 500), (100, 4, 610),
                              (120, 7, None), (34, 2, None)]:
        yield story(width, LONG * n, ceiling=ceiling)
    yield story(36, ceiling=100)
    yield story(90)
    yield story(40)
    yield story(78, SECOND)
    yield story(66, SECOND, ceiling=560)
    for w, cols in product((35, 75, 120), (1, 2)):
        yield story(w, BREAK, cols)
    yield story(37, writing="vertical-lr")
    yield story(37, writing="horizontal-tb")
    unscaled = story(37)
    unscaled["config"]["pageTemplates"][0]["frames"][0]["fit"] = dict(shrinkText=False)
    yield unscaled
    corner = "bottom-left"
    yield story(37, anchor=corner)
    yield story(37, "A.", anchor=corner)
    yield story(37, ceiling=105, anchor=corner)
    yield story(37, anchor="below")
    yield story(75, SECOND, anchor=corner)
    yield story(35, BREAK, 2, anchor=corner)
    yield story(37, writing="horizontal-tb", page=True, anchor=corner)
    yield story(37, writing="vertical-lr", anchor=corner)
    yield story(75, anchor=corner)
    yield story(37, ceiling=500, anchor=corner)
    kinds = ("free", "title", "limit", "continue", "locked", "min")
    bodies = (FIRST, "Word.\n\nSecond.\n\nThird.", LONG * 3)
    for page, w, kind, body, cols in product((False, True), (35, 70, 105, 155), kinds, bodies, (1, 2)):
        ceiling = 380 if kind in ("limit", "continue") else None
        yield story(w, body, cols, ceiling, writing="horizontal-tb" if page else "vertical-rl",
                    anchor="below", page=page, kind=kind)


def run(work, engine, edits):
    work.mkdir(parents=True)
    source, old, new = (work / f"{stem}.jsonl" for stem in ("cases", "reference", "native"))
    cases = [dict(key=f"turned/{i}", **sample) for i, sample in enumerate(examples())]
    source.write_text("".join(json.dumps(c) + "\n" for c in cases), encoding="utf-8")
    subprocess.run(["node", TREE / "reference.mjs", source, old], check=True)
    # Use document_tree's small collection for native and WASM. The
    # exchange key includes the entire font collection in registration order.
    native = work / "cases.json"
    native.write_text(json.dumps(dict(cases=cases)), encoding="utf-8")
    subprocess.run([engine, native, new], check=True)
    faults = 0
    with old.open("rb") as a, new.open("rb") as b:
        for case, x, y in zip(cases, a, b, strict=True):
            key, verdict, first = public.verdict((case["key"], x, y))
            if verdict != "equal":
                print(key, verdict, first[:1])
                faults += 1
    print(len(cases), "frames,", faults, "differences")
    if edits:
        result = subprocess.run([engine, native, work / "changes.jsonl"], check=True, capture_output=True,
                                env=dict(os.environ, EDITS="6", WIDE="1"))
        (work / "edits.log").write_bytes(result.stdout + result.stderr)
        checked = [line.split(b" kept ")[0].decode() for line in result.stdout.splitlines() if b" kept " in line]
        if len(result.stdout.splitlines()) != len(checked) or checked != [c["key"] for c in cases]:
            raise SystemExit("Check edits.log for a divergent or missing edit")
        print(len(checked), "edit sequences agree with fresh layout")
    if faults or len(cases) != 322:
        raise SystemExit(1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("engine", type=Path)
    parser.add_argument("--edits", action="store_true")
    args = parser.parse_args()
    run(args.work.resolve(), args.engine.resolve(), args.edits)
