#!/usr/bin/env python3
"""Compare offline CLI reports in fresh processes. Never edit a reference run."""
import argparse
import collections
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
LANTERN = ROOT / "docs/examples/open-bundle/lantern.postext"
CHECK = ("check",)


def corpus():
    yield "inventory", ("info", str(LANTERN), "--pages"), None
    yield "lantern", ("check", str(LANTERN), "--preflight"), None
    yield "selection", ("info", str(LANTERN), "--pages", "--chapters", "2-"), None
    yield "strict", ("check", str(LANTERN), "--preflight", "--strict"), None
    yield "policy", ("check", str(LANTERN), "--preflight", "--fail-on", "preflight.smallProcessText"), None
    single = dict(layout={"layoutType": "single"}, header={"elements": []}, footer={"elements": []})
    for name, md in [
        ("simple", "A paragraph to read.\n\nThe second paragraph."),
        ("new-page", "First.\n\n:::pagebreak\n\nLast."),
        ("heading", "# Book\n\n### Lost level\n\n## Chapter\n\n#### Too deep\n\nText."),
        ("box", "It was\n\n:::callout{title=\"Stop\"}\nA remark.\n:::\n\nnever too late."),
        ("punctuation", "The end.\"\n\n:::callout\nA remark.\n:::\n\nnow we can stop."),
        ("table", "It was\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nnever too late."),
        ("note", "Earlier.[^one]\n\n[^one]: A footnote."),
        ("list", "- One\n- Two\n- Three"),
        ("ref-table", "Some words :ref{id=\"map\"}.\n\nSee [Table 1](#map) and [Figure 20](#map)."),
        ("inline-code", "See :ref{id=map}.\n\n`[Table 4](#map)` and `:ref{id=map text=\"Fig. 5\"}`."),
    ]:
        yield name, CHECK, ([md], single)
    numbered = dict(single, headings={"levels": [{"level": 1, "numberingTemplate": "{1}"},
                                                 {"level": 2, "numberingTemplate": "{1}.{2}"}]})
    opening = "---\ntitle: Rivers\n---\n\n# First {#ch-one}\n\nSee :ref{id=map} and :ref{id=plan}.\n\n## Method {#method}\n\nText."
    refs = [
        "[Figure 1.1](#map) and [Figure 1.1](#plan).",
        "[Table 1.1](#map) or [Table 1.2](#plan).",
        "[section 1.2](#method) and [Chapter 1](#ch-one).",
        "[§ 1–1](#method) and [§ 2](#method).",
        "See :ref{id=plan text=\"Fig. 1.1\"} and Table :ref{id=map style=number}.",
        "Table~\\ref{map} and Figure~\\ref{plan}.",
        "See [in 2020](#map), [Fig. 7](#fig:map) and [Figure 6](#missing).",
    ]
    for i, line in enumerate(refs):
        yield "refs-" + str(i), CHECK, ([opening, "# Next\n\n" + line], numbered)
    for i, (fg, bg, size, weight, level, mode, allow) in enumerate([
        ("#767676", "#ffffff", 10, 400, "AA", "screen", []),
        ("#777777", "#ffffff", 10, 400, "AA", "screen", []),
        ("#b7820f", "#ffffff", 18, 400, "AA", "screen", []),
        ("#b7820f", "#ffffff", 14, 700, "AA", "screen", []),
        ("#b7820f", "#ffffff", 14, 600, "AA", "screen", []),
        ("#b7820f", "#ffffff", 18, 400, "AAA", "screen", []),
        ("#999999", "#ffffff", 10, 400, "AA", "screen", [{"fg": "#999", "reason": "Brand"}]),
        ("#999999", "#ffffff", 10, 400, "AA", "screen", [{"bg": "#000", "reason": "Other"}]),
        ("#ffffff", "#1a1a1a", 7, 400, "AA", "print", []),
        ("#eeeeee", "#222222", 9, 300, "AA", "both", []),
        ("#333333", "#1a1a1a", 10, 400, "AAA", "both", []),
        ("#b7820f", "#ffffff", 10, 400, "AA", "print", []),
        ("#aaaaaa", "#ffffff", 10, 400, "AAA", "both", []),
        ("#aaaaaa", "#ffffff", 10, 400, "AA", "auto", []),
    ]):
        config = dict(single, bodyText={"fontSize": {"value": size, "unit": "pt"}, "fontWeight": weight,
                                        "color": {"model": "hex", "hex": fg}},
                      page={"backgroundColor": {"model": "hex", "hex": bg}},
                      contrast={"level": level, "mode": mode, "allow": allow})
        yield "contrast-" + str(i), CHECK, (["First line.\n\nLast paragraph."], config)


def record(out, command, repetitions):
    native = command is not None
    executable = [str(command.resolve())] if native else [
        str(ROOT / "packages/postext-cli/node_modules/.bin/bun"), str(ROOT / "packages/postext-cli/src/main.ts")]
    result = dict(backend="native" if native else "bun", platform=platform.platform(), samples={})
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        env = dict(os.environ, POSTEXT_CACHE_DIR=str(root / "cache"), NO_COLOR="1")
        if native:
            env["PATH"] = ""
        (root / "res").mkdir()
        for name in ("map", "plan"):
            (root / f"res/{name}.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="30"><rect width="120" height="30"/></svg>')
        for name, base, data in corpus():
            args = [*executable, *base, "--json", "--offline"]
            if data:
                chapters, config = data
                for i, markdown in enumerate(chapters):
                    f = f"{i+1:02}.md"
                    (root / f).write_text(markdown, encoding="utf-8")
                    args.append(f)
                (root / "config.json").write_text(json.dumps(config))
                args += ["--config", "config.json", "--resources", "res"]
            samples = []
            reference = None
            for _ in range(repetitions):
                start = time.perf_counter_ns()
                proc = subprocess.run(args, cwd=root, env=env, capture_output=True, timeout=60)
                wall = (time.perf_counter_ns() - start) / 1e6
                if proc.returncode not in (0, 3):
                    raise RuntimeError(f"{name} {proc.returncode} {proc.stderr[-500:]} {proc.stdout[-500:]}")
                report = json.loads(proc.stdout)
                stages = report.pop("timings")
                report.pop("engine", None)
                if reference is not None and report != reference:
                    raise RuntimeError(f"Unstable {name}")
                reference = report
                samples.append(dict(wallMs=wall, stages=stages))
            result["samples"][name] = dict(report=reference, samples=samples)
    with out.open("x") as f:
        json.dump(result, f, ensure_ascii=False, separators=(",", ":"))
        f.write("\n")
    print(len(result["samples"]), "cases", repetitions, "runs")


def compare(reference, candidate):
    old, new = (json.loads(p.read_text())["samples"] for p in (reference, candidate))
    assert old.keys() == new.keys()
    stats = collections.Counter()
    for name, case in old.items():
        a, b = case["report"], new[name]["report"]
        delta = [k for k in sorted(a.keys() | b.keys()) if a.get(k) != b.get(k)]
        if delta:
            print(name, *delta)
            stats.update(delta)
    for result in (old, new):
        print("median wall ms", round(statistics.median(
            s["wallMs"] for r in result.values() for s in r["samples"]), 3))
    print("differences by field", dict(stats))
    return bool(stats)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--command", type=Path)
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.compare:
        raise SystemExit(int(compare(args.compare, args.out)))
    if args.runs < 1:
        parser.error("--runs must be positive")
    record(args.out, args.command, args.runs)
