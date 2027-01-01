"""Repeat the movable-card tests for #2856 and #2857 from the repository root.

   python3 -B rust/migration/findings/anchored.py cases > "$d/cases.jsonl"
   bun rust/migration/tree/reference.mjs "$d/cases.jsonl" "$d/old.jsonl"
   "$tree" "$d/cases.jsonl" "$d/native.jsonl"
   python3 -B rust/migration/findings/anchored.py check "$d" > "$d/apply.jsonl"
   "$tree" "$d/apply.jsonl" "$d/tested.jsonl" --findings
   python3 -B rust/migration/findings/anchored.py applied "$d"

The tree example uses the pinned fonts in openers/faces.mjs. Use an
unbundled 1.x build for POSTEXT_LETTER_DIST. Neither pass changes a baseline.
"""
import copy
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tree"))
import compare


def px(value):
    return {"value": value, "unit": "px"}


def cases():
    line = "The river comes down from the hills and turns past the old mill before it reaches the town. "
    resource = dict(id="pic", typeId="figure", kind="svg",
                    svg=dict(fileId="pic", intrinsicWidth=400, intrinsicHeight=300))
    page = dict(width=px(1000), height=px(1400),
                margins={k: px(60) for k in ("left", "right", "bottom", "top")})
    body = dict(fontFamily="EB Garamond", fontSize=px(32), lineHeight=px(42),
                firstLineIndent=px(0), hyphenation={"enabled": False})
    group = dict(name="pair", kind="stack", frames=["body", "card"], gap=px(12))
    for n in range(12, 25):
        story = ("::::page{template=p}\n:::frame{slot=body}\n" + line * n +
                 "\n:::\n:::frame{slot=card}\nLabel\n:::\n:::frame{slot=art}\n"
                 '::resource{id="pic"}\n:::\n::::')
        for height in range(180, 261, 8):
            frames = [
                dict(name="body", width=px(800), fit={"minScale": 0.65}),
                dict(name="card", width=px(800), minHeight=px(height)),
                dict(name="art", width=px(320), placement=dict(anchor=dict(to="#card", edge="right"))),
            ]
            config = dict(page=page, layout=dict(layoutType="single"), bodyText=body,
                          header={"elements": []}, footer={"elements": []},
                          pageTemplates=[dict(id="p", frames=frames, groups=[group])])
            yield dict(key=f"s/{n * 1000 + height}", locale="en", config=config,
                       chapters=[dict(title="A", file="a.md", markdown=story)], resources=[resource])


def rows(folder, name):
    with (folder / (name + ".jsonl")).open(encoding="utf-8") as file:
        yield from map(json.loads, file)


def misplaced(notice):
    return notice["kind"] == "frameOutsideArea" and notice["frame"] == "art"


def proposals(case, native):
    for notice in native["contentWarnings"]:
        if not misplaced(notice):
            continue
        changes = [p for p in notice["proposals"] if p["kind"] in {"minHeight", "maxHeight"}]
        assert [p["kind"] for p in changes] == ["maxHeight", "minHeight"], case["key"]
        for change in changes:
            edited = copy.deepcopy(case)
            edited["key"] += "/" + change["kind"]
            node = edited["config"]
            for part in change["path"].split("/")[1:-1]:
                node = node[int(part)] if isinstance(node, list) else node[part]
            node[change["kind"]] = change["value"]
            yield edited


def check(folder):
    report = compare.Report(None)
    tested = 0
    for case, old, new in zip(cases(), rows(folder, "old"), rows(folder, "native"), strict=True):
        key = case["key"]
        assert key == old["key"] == new["key"], key
        a, b = old["tree"], new["tree"]
        assert a and b, key
        for edited in proposals(case, b):
            print(json.dumps(edited))
            tested += 1
        a.pop("blocks", None)
        compare.names.clear()
        oracle = compare.settle(a)
        compare.names.clear()
        report.walk(oracle, compare.settle(b), "", key)
    # Inspect the height suggestions by applying them below. 1.x uses
    # natural line widths in overlap areas (decision 468).
    for (field, how), (count, keys, first) in sorted(report.rows.items()):
        print(len(keys), count, field, how, first, file=sys.stderr)
        assert field.startswith(".contentWarnings.frameOutsideArea[].proposals") or field in {
            ".pages[].composed.log[].areaMm2",
            ".contentWarnings.frameCovered[].overlapMm2",
        }, first
    assert tested == 274, tested
    print("143 layouts match outside the listed advice and areas", file=sys.stderr)


def applied(folder):
    seen = set()
    for case, result in zip(rows(folder, "apply"), rows(folder, "tested"), strict=True):
        key = case["key"]
        assert key == result["key"] and key not in seen, key
        assert result["findings"] is not None, result.get("error")
        assert not any(map(misplaced, result["findings"])), key
        seen.add(key)
    assert len(seen) == 274
    print(f"{len(seen)} individual height changes cleared the overhang")


if __name__ == "__main__":
    if sys.argv[1:] == ["cases"]:
        for item in cases():
            print(json.dumps(item))
    else:
        {"check": check, "applied": applied}[sys.argv[1]](Path(sys.argv[2]))
