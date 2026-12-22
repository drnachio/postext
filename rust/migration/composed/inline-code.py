"""Check text and label geometry, then report edit and composition costs."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import runpy

shared = runpy.run_path(str(Path(__file__).with_name("part-pages.py")))
compare, timings = shared["compare"], shared["timings"]
PINS = [
    "3d6fdd545863b70870f4394af76079070baf06589589a593c3771e5145a1d3c0",
    "5bcc5b0da687d638f54a9d08d350707bda0a7015a548586186ad8a325e54a013",
]


def check(value, error):
    if not value:
        raise ValueError(error)


SCRIPT_RUNS = "99d207e3e428e6d22ec171b13cfe14555a0ae8e3eb77b858f3b336c1defa2eee"
SCRIPT_JOINS = "80f6aeb93ef70a859e812d103ba0968a29706cb61d70aa3b83795e021236d1a7"
CELL_RUNS = "fff44842da40f17149c4c8b12de801955a7df199519b5722bc0f5c915d707731"
CELL_JOINS = "13045db02142c868074eac10e94753a593097e1fa5ea2529af08af4153896039"
OBJECT_CELLS = "8d2ce31f8d5d7929c155e417dffde7d4a066f96baebcf5e0078f896cb4914fc6"
NEIGHBOURS = "a02272ac3537e49ec3db7920d1e6da4254291a1f5f3c242d6c8d1c91fd99d867"
TERMINAL = "33a1673d4587c9fe14f78cdb913b7cceb0ee37d1d914dd694a1608cc11262c72"
SUFFIX = "36defdc9668a931d4af6f54263be32e67a070904d6483d30367a3b8b3e95131d"
TRIMMED = "9c333c3738f45ec7db18f5fe8ccad5944957baf0f68e7569a1340b00eb8e201f"
DIRECTIONS = "caeb7b423b84f63b50b76ed4f0230f74c4303721d48dbf51d1133c5feb519694"
PLACEMENT = "3b225a605618184d9bc58a71ec127a53bed63cc717e5d33e4f4a91df6748988a"


DIVISIONS = "257fb289469f597a290d5fa9fe72d3d471564ed641b0b7e889745c7e87b7c387"
EDGES = "fd6249a86f7c90f65a0d7ce2082b38b813f407277921b1c110b932eec8fa7068"
HANGING = "00d0db8b7605e82fa304fa6c5cef579af8292629403eb899365f69c6955283b9"
BREAK_INFO = "9a92111e5e4214a55df97022e05c3b63c5cf26eb11b567b5ef42a4ea2a1e895e"
THRESHOLDS = "f4e9a1efd37bb25cec6e6a7ca43ef80dd71dc2da987778c834923549a3e91808"
ZONES = "681ad6381f673937f48cdc538d8ae221d77044ed2d37418d1ab5c140c25e1364"
RAGGED_DICTIONARY = "0641907307c7efa81aa3b7ae3f8b362152de3b21ae29b83683605cd20bf302f9"
DICTIONARY = "77016046320aabc50b31c62e3c5449f52e1a7e44bfcf0021bd5d51fc14a65f9c"
SLASHES = "52b1ba6f1cfa1d492b38dacb7ceabe8a3e97e183e8a648663ef2da6f022a8647"
JOINTS = "dae59a7e88937d0917d96096d5dd9f1e354c0067598982d6248c900f6258a55a"
NUMBERS = "36a56a944e6d02cb41660f8537e995985aa455ce825c367677220ad4a3be576b"
FORCED = "e0552b43043d8a67cbac394ac345e5ed823e4f315127d839b73957ab8f276159"


def prior_em_ratios(lines):
    """Recover the two incorrect attempts to stretch a fixed leading em cell."""
    expected = {"space-em-plain-28", "space-em-greedy-28"}
    result = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        if key in expected:
            expected.remove(key)
            obs = row["observed"]
            check(obs["paint"][3:5] == [[3, "\u2003", 18, 12], [3, "ink", 30, 14.904]], key)
            check(obs["spacing"] == [[None, None, 0]] * 5, key)
            def field(ratios):
                return b'"spacing":' + json.dumps(ratios, separators=(",", ":")).encode()

            current = field(obs["spacing"])
            check(line.count(current) == 1, key)
            previous = obs["spacing"].copy()
            previous[3] = [None, 5.456666666666667, 0]
            old = field(previous)
            line = line.replace(current, old)
        result.append(line)
    check(not expected, expected)
    return result


def prior_space_ranges(lines):
    """Prove that #2540 changes exactly six source intervals and no other data."""
    expected = {
        "space-em-plain-28": ("[[0,4],[5,9],[9,13],[13,17],[18,22]]", "[[0,4],[5,9],[9,13],[14,18],[18,22]]"),
        "space-em-digits-28": ("[[0,4],[5,8],[8,9],[9,12],[12,13],[13,16],[17,21]]",
                               "[[0,4],[5,8],[9,10],[10,13],[13,14],[14,17],[17,21]]"),
    }
    expected["space-em-greedy-28"] = expected["space-em-plain-28"]
    result = []
    for line in lines:
        key = json.loads(line)["key"]
        if key in expected:
            new, old = (('"ranges":' + v).encode() for v in expected.pop(key))
            check(line.count(new) == 1, key)
            line = line.replace(new, old)
        result.append(line)
    check(not expected, expected)
    return b"".join(result)


def prior_suffix(lines):
    """Check all sixteen shared starts and reconstruct the unmodified host bytes."""
    expected = {
        f"{sample}-{kind}-rtl-{loc}": offset
        for sample, offset in (("strong", 12), ("link", 31), ("code", 10), ("double", 18))
        for kind in ("em", "nbsp")
        for loc in ("end", "next")
    }
    result = []
    for line in lines:
        row = json.loads(line)
        key = row["key"]
        if key in expected:
            offset = expected.pop(key)
            hits = row["observed"]["hits"]
            check(hits[1] == [offset, offset, 0], key)
            new = json.dumps(hits, separators=(",", ":")).encode()
            hits[1][1] = 0
            old = json.dumps(hits, separators=(",", ":")).encode()
            check(line.count(new) == 1, key)
            line = line.replace(new, old)
        result.append(line)
    check(not expected, expected)
    return b"".join(result)


def prior_code_space(lines):
    """Prove the old 1.x digest after undoing just the twelve shifted ranges."""
    expected = {f"{mode}-leading-{w}" for mode in ("horizontal-tb", "vertical-rl")
                for w in (25, 31, 37, 43, 68, 85)}
    restored = []
    for line in lines:
        row = json.loads(line)
        if row["key"] in expected:
            key = row["key"]
            expected.remove(key)
            text = row["markdown"]
            old = row["observed"]
            check(text == "先生の本に` echo `と私の名。", key)
            ranges = old["ranges"]
            check(len(ranges) == len(old["words"]), key)
            anchor = text.index(" ")
            check(any(a == anchor for a, _ in ranges), key)
            end, before = 0, []
            for (a, b), (_, word) in zip(ranges, old["words"]):
                check(a == end and text[a:b].replace("`", "") == word, (key, a, b))
                end = b
                # The old scanner skipped a separator after the preceding
                # line, counted it a second time and clipped at block end.
                before.append([a + 1, min(len(text), b + 1)] if a >= anchor else [a, b])
            check(end == len(text), key)
            def encoded(items):
                return b'"ranges":' + json.dumps(items, separators=(",", ":")).encode()
            check(line.count(encoded(ranges)) == 1, key)
            line = line.replace(encoded(ranges), encoded(before))
        restored.append(line)
    check(not expected, sorted(expected))
    return b"".join(restored)


def prior_math(lines, placement):
    """Only the previously unloaded formula may change in a ready host."""
    rows = {json.loads(line)["key"]: line for line in lines}
    cold = rows["mixed"]
    loaded = rows["math-loaded"].replace(b'"key":"math-loaded"', b'"key":"mixed"')
    check(cold == loaded, "ready formula must match the loaded twin")
    replacements = [
        (b"116.70171975000002", b"115.83834375000002"),
        (b"116.88019631250002", b"116.01682031250002") if placement
        else (b"98.88019631250002", b"98.01682031250002"),
    ]
    original = cold
    for new, old in replacements:
        check(original.count(new) == 1, new)
        original = original.replace(new, old)
    return [original if line == cold else line for line in lines]


def records(path, args, verify=False):
    data = path.read_bytes()
    if verify:
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        lines = body.splitlines(keepends=True)
        if args.corrected_terminal:
            prior = runpy.run_path(str(Path(__file__).with_name("final-stretch.py")))["prior_terminal"]
            body = prior(lines, args.edges)
            lines = body.splitlines(keepends=True)
        if args.math_ready:
            lines = prior_math(lines, args.placement)
            body = b''.join(lines)
        if args.corrected_hanging:
            prior = runpy.run_path(str(Path(__file__).with_name("hanging-geometry.py")))["prior_hanging"]
            body = prior(lines, args.joints)
            lines = body.splitlines(keepends=True)
        if args.script_joins:
            check(hashlib.sha256(body).hexdigest() == (SCRIPT_RUNS if args.cell_runs else SCRIPT_JOINS), path)
        elif args.cell_runs:
            if args.corrected_code_space:
                body = prior_code_space(lines)
            check(hashlib.sha256(body).hexdigest() == CELL_RUNS, path)
        elif args.cell_joins:
            check(hashlib.sha256(body).hexdigest() == CELL_JOINS, path)
        elif args.object_cells:
            check(hashlib.sha256(body).hexdigest() == OBJECT_CELLS, path)
        elif args.neighbours:
            check(hashlib.sha256(body).hexdigest() == NEIGHBOURS, path)
        elif args.terminal:
            check(hashlib.sha256(body).hexdigest() == TERMINAL, path)
        elif args.suffix:
            original = prior_suffix(lines) if args.corrected_suffix else body
            check(hashlib.sha256(original).hexdigest() == SUFFIX, path)
        elif args.trimmed:
            check(hashlib.sha256(body).hexdigest() == TRIMMED, path)
        elif args.directions:
            if args.corrected_labels:
                prior = runpy.run_path(str(Path(__file__).with_name("label-geometry.py")))["prior_labels"]
                body = prior(lines, compare)
            check(hashlib.sha256(body).hexdigest() == DIRECTIONS, path)
        elif args.divisions:
            if args.corrected_cuts:
                prior = runpy.run_path(str(Path(__file__).with_name("space-remainders.py")))["prior_remainders"]
                body = prior(lines)
            check(hashlib.sha256(body).hexdigest() == DIVISIONS, path)
        elif args.hanging:
            if args.corrected_edges:
                prior = runpy.run_path(str(Path(__file__).with_name("detached-geometry.py")))["prior_edge_hits"]
                body = prior(lines)
            check(hashlib.sha256(body).hexdigest() == (EDGES if args.edges else HANGING), path)
        elif args.break_info:
            check(hashlib.sha256(body).hexdigest() == BREAK_INFO, path)
        elif args.thresholds:
            check(hashlib.sha256(body).hexdigest() == THRESHOLDS, path)
        elif args.zones:
            check(hashlib.sha256(body).hexdigest() == ZONES, path)
        elif args.slashes:
            pin = RAGGED_DICTIONARY if args.ragged_dictionary else DICTIONARY if args.dictionary else SLASHES
            check(hashlib.sha256(body).hexdigest() == pin, path)
        elif args.joints:
            if args.fixed_cells:
                lines = prior_em_ratios(lines)
            original = prior_space_ranges(lines) if args.corrected_spaces else body
            check(hashlib.sha256(original).hexdigest() == JOINTS, path)
        elif args.numbers:
            check(hashlib.sha256(body).hexdigest() == NUMBERS, path)
        elif args.forced or args.placement:
            check(hashlib.sha256(body).hexdigest() == (FORCED if args.forced else PLACEMENT), path)
        else:
            check([hashlib.sha256(b"".join(v)).hexdigest() for v in (lines[:75], lines[75:])] == PINS, path)
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    expected = 120 if args.suffix else 420 if args.terminal else 480 if args.trimmed or args.divisions else 234 if args.directions else 1008 if args.edges else 176 if args.hanging else 262 if args.numbers else 240 if args.forced else 196 if args.placement else 80
    if args.cell_joins or args.cell_runs:
        expected = 484 if args.script_joins else 264
    if args.object_cells:
        expected = 172
    if args.neighbours:
        expected = 254
    if args.break_info:
        expected = 2790
    if args.joints:
        if args.thresholds:
            expected = 714
        elif args.zones:
            expected = 520
        elif args.dictionary or args.ragged_dictionary:
            expected = 352
        else:
            expected = 572 if args.slashes else 369
    check(len(result) == len(rows) == expected, path)
    return result


def main():
    parser = ArgumentParser()
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--math-ready", action="store_true", help="check the initialized formula and restore the old pin")
    parser.add_argument("--corrected-labels", action="store_true", help="require shaped code stops and padding hits")
    parser.add_argument("--fixed-cells", action="store_true", help="require the two fixed U+2003 cells in #2543")
    dictionaries = parser.add_mutually_exclusive_group()
    dictionaries.add_argument("--dictionary", action="store_true", help="request English hyphenation with ragged defaults")
    dictionaries.add_argument("--ragged-dictionary", action="store_true", help="enable hyphenation for ragged lines")
    parser.add_argument("--thresholds", action="store_true", help="kerning and tracking near a break (#2561)")
    parser.add_argument("--zones", action="store_true", help="ragged dictionary and authored breaks (#2562)")
    parser.add_argument("--slashes", action="store_true", help="ordinary and emergency slash breaks (#2561)")
    parser.add_argument("--corrected-spaces", action="store_true", help="require the exact #2540 source change")
    parser.add_argument("--corrected-hanging", action="store_true", help="require the exact #2541 changes")
    parser.add_argument("--corrected-terminal", action="store_true", help="require the reviewed #2546 changes")
    parser.add_argument("--corrected-edges", action="store_true", help="require the reviewed #2543 changes")
    parser.add_argument("--corrected-cuts", action="store_true", help="require the measured #2548 remainders")
    parser.add_argument("--time-cuts", action="store_true", help="time the extra #2548 controls")
    parser.add_argument("--divisions", action="store_true", help="discretionaries near a U+3000 cell (#2543)")
    parser.add_argument("--edges", action="store_true", help="extended #2543 U+3000 sweep")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--terminal", action="store_true", help="compare final-glue cases (#2546)")
    mode.add_argument("--trimmed", action="store_true", help="compare source and visible edges at the end of a block")
    mode.add_argument("--directions", action="store_true", help="compare physical text, code and caret geometry")
    mode.add_argument("--hanging", action="store_true", help="check optical line ends and the selection around U+3000")
    mode.add_argument("--break-info", action="store_true", help="check VDT break flags and preflight findings")
    mode.add_argument("--joints", action="store_true", help="check identifier breaks, links and character spaces")
    mode.add_argument("--numbers", action="store_true", help="check overflow in text and named resource fields")
    mode.add_argument("--forced", action="store_true", help="check the plain breaker and separate ink from line boxes")
    mode.add_argument("--cell-runs", action="store_true", help="source and inner advances of the same words")
    mode.add_argument("--cell-joins", action="store_true", help="spaces and hyphens between CJK code words")
    mode.add_argument("--object-cells", action="store_true", help="positioned labels in CJK and prediction edits")
    mode.add_argument("--neighbours", action="store_true", help="CJK, case and invisible code words (#2579)")
    mode.add_argument("--placement", action="store_true", help="check actual display positions and justification")
    parser.add_argument("--suffix", action="store_true", help="probe both sides of visible suffix spaces")
    parser.add_argument("--script-joins", action="store_true", help="CJK examples with changes of script at a joint")
    parser.add_argument("--corrected-code-space", action="store_true", help="prove each leading space against the 1.x ranges")
    parser.add_argument("--corrected-suffix", action="store_true", help="prove the sixteen shared starts against the original pin")
    args = parser.parse_args()
    if args.suffix and not args.trimmed:
        parser.error("--suffix requires --trimmed")
    if args.script_joins and not (args.cell_runs or args.cell_joins):
        parser.error("--script-joins requires --cell-runs or --cell-joins")
    if args.corrected_code_space and (not args.cell_runs or args.script_joins):
        parser.error("--corrected-code-space requires the original --cell-runs series")
    if args.corrected_suffix and not args.suffix:
        parser.error("--corrected-suffix requires --suffix")
    if args.math_ready and any((args.terminal, args.trimmed, args.directions, args.hanging, args.joints, args.numbers, args.forced)):
        parser.error("--math-ready only applies to the two inline code modes")
    if args.corrected_labels and not args.directions:
        parser.error("--corrected-labels requires --directions")
    if args.corrected_terminal and not (args.terminal or args.corrected_edges):
        parser.error("--corrected-terminal requires --terminal or --corrected-edges")
    if args.corrected_edges and not args.edges:
        parser.error("--corrected-edges requires --edges")
    if (args.time_cuts or args.corrected_cuts) and not args.divisions:
        parser.error("--time-cuts and --corrected-cuts require --divisions")
    if args.divisions and (not args.hanging or args.corrected_hanging or args.edges):
        parser.error("--divisions requires --hanging alone")
    if args.edges and (not args.hanging or args.corrected_hanging):
        parser.error("--edges requires --hanging alone")
    if args.corrected_hanging and not (args.hanging or args.joints):
        parser.error("--corrected-hanging requires --hanging or --joints")
    if args.thresholds and args.zones:
        parser.error("choose either --thresholds or --zones")
    if (args.zones or args.thresholds) and (not args.joints or args.corrected_hanging or args.corrected_spaces or args.slashes):
        parser.error("these break controls require --joints with the original measurements")
    if (args.dictionary or args.ragged_dictionary) and not args.slashes:
        parser.error("dictionary controls require --slashes")
    if args.slashes and (not args.joints or args.corrected_hanging or args.corrected_spaces):
        parser.error("--slashes requires --joints with the original measurements")
    if args.fixed_cells and not args.corrected_spaces:
        parser.error("--fixed-cells requires --corrected-spaces")
    if args.corrected_spaces and not args.joints:
        parser.error("--corrected-spaces requires --joints")
    control = records(args.wasm, args, True)
    addon = records(args.addon, args, True)
    native = records(args.rust, args)
    check(list(control) == list(addon) == list(native), "control order")
    mismatches, complete, diagnostics = [], [], {}
    counts, matches = Counter(), Counter()
    for key, row in control.items():
        if (args.neighbours or args.object_cells) and "error" in native[key]:
            check(row["observed"] == addon[key]["observed"], key)
            counts.update({k: len(v) for k, v in row["observed"].items()})
            mismatches.append([key, "compose", "success", native[key]["error"]])
            diagnostics[key] = [native[key]["error"]]
            continue
        old, new = row["observed"], native[key]["observed"]
        check(old == addon[key]["observed"] and old.keys() == new.keys(), key)
        initial = len(mismatches)
        for k, sequence in old.items():
            counts[k] += len(sequence)
            if finding := compare(sequence, new[k], k):
                mismatches.append([key, *finding])
            else:
                matches[k] += 1
        if initial == len(mismatches):
            complete.append(key)
        if (args.edges or args.divisions) and args.require:
            warnings = native[key]["issues"].count("raggedLine")
            check(warnings == sum(v[1] is not None for v in old["spacing"]), (key, "raggedLine"))
        if native[key]["issues"]:
            diagnostics[key] = native[key]["issues"]
    expected = Counter(words=144, ranges=144, ink=144, chips=150, faces=150)
    if args.cell_runs or args.cell_joins:
        lines, boxes = (1834, 788) if args.script_joins else (1002, 414)
        expected = (Counter(words=lines, ranges=lines, ink=lines, chips=boxes, faces=boxes)
                    if args.cell_runs else Counter(labels=lines, spacing=lines, paint=boxes, warnings=0))
    if args.object_cells:
        expected = Counter(labels=484, spacing=484, paint=132, warnings=0)
    if args.neighbours:
        expected = Counter(words=904, ranges=904, ink=904, chips=279, faces=279)
    if args.placement:
        expected = Counter(labels=439, spacing=439, paint=277, warnings=79)
    if args.forced:
        expected = Counter(words=1367, ranges=1367, boxes=1367, paint=1633, spacing=1367)
    if args.numbers:
        expected = Counter(words=698, ranges=698, ink=698, numbers=60, fields=72, warnings=82)
    if args.thresholds:
        expected = Counter(words=2047, ranges=2047, boxes=2047, paint=3929, spacing=2047, links=0)
    elif args.zones:
        expected = Counter(words=2086, ranges=2086, boxes=2086, paint=6140, spacing=2086, links=0)
    elif args.ragged_dictionary:
        expected = Counter(words=984, ranges=984, boxes=984, paint=1586, spacing=984, links=0)
    elif args.dictionary:
        expected = Counter(words=977, ranges=977, boxes=977, paint=1565, spacing=977, links=0)
    elif args.slashes:
        expected = Counter(words=1566, ranges=1566, boxes=1566, paint=2579, spacing=1566, links=166)
    elif args.joints:
        expected = Counter(words=1173, ranges=1173, boxes=1173, paint=2505, spacing=1173, links=95)
    if args.hanging:
        expected = Counter(words=543, ranges=543, boxes=543, paint=1033, spacing=543,
                           stops=772, hits=772, highlights=386)
    if args.directions:
        expected = Counter(words=258, ranges=258, labels=234, boxes=174, stops=468,
                           inner=702, hits=1170, highlights=234, slices=234)
        if args.corrected_labels:
            expected["padding"] = 696
    if args.terminal:
        n = 859 if args.corrected_terminal else 967
        expected = Counter(words=n, ranges=n, stops=1260, hits=1260, highlights=840)
    if args.trimmed:
        expected = Counter(words=720, ranges=720, stops=1440, hits=1440, highlights=960)
    if args.suffix:
        expected = Counter(stops=240, hits=240)
    if args.divisions:
        expected = Counter(words=1992, ranges=1992, boxes=1992, paint=2968, spacing=1992,
                           stops=1440, hits=1440, highlights=720)
    if args.edges:
        n = 2882 if args.corrected_terminal else 2890
        expected = Counter(words=n, ranges=n, boxes=n, paint=5488 if args.corrected_edges else 5424, spacing=n,
                           stops=4200, hits=4200, highlights=2100)
    if args.break_info:
        expected = Counter(words=8595, ranges=8595, flags=2424, divisions=480, overflow=41, findings=521)
    check(counts == expected, counts)
    if args.time_cuts:
        extra = {f"{p}-{a}-{b}" for p in ("twice-18", "twice-23", "vowel-18")
                 for a in ("justify", "right") for b in ("best", "greedy")}
        for key in extra:
            check(len(control[key]["times"]) == len(addon[key]["times"]) == 101, key)
            control[key] = dict(control[key], measure=True)
    costs = timings(control, addon, native)
    if any(row["times"] for row in control.values()) or any("cost" in row for row in native.values()):
        check(set(costs) == {k for k, row in control.items() if row["measure"]}, "missing timings")
    print("Fully matched", len(complete), "/", len(control), "cases with findings", len(diagnostics))
    print("Cases matching each field", {k: matches[k] for k in counts})
    report = dict(controls=counts, matching=matches, complete=complete, firstByField=mismatches,
                  nativeDiagnostics=diagnostics, costs=costs)
    if args.report:
        with args.report.open("x") as f:
            print(json.dumps(report, ensure_ascii=False, indent=2), file=f)
    if args.require:
        check(not mismatches, mismatches[:3])


if __name__ == "__main__":
    main()
