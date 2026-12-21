"""Verify original-host Arabic traces, direct glyphs and editing geometry."""
from argparse import ArgumentParser
from collections import Counter
import json
import math
import os
from pathlib import Path
import re
import subprocess
from compare import difference
from verify import digest, traces

HERE = Path(__file__).resolve().parent
PIN = "57faae87c75fba7ca34e8c6873d18623c30fd4c70b86305f30485c0108c53ef5"
EDGES = "a1c7182616d529dddf3a292e771787796189cd9216ed31da74632f73eb97e533"
DIVISIONS = "d42c593b6cd46a5d03cc2db85f1ecacc5acc86a851bde8b16657b338385059f9"
CONTEXTS = "48967017811cc5f04b6b2a12e6f09816452cac42e5e27dfa7fa3dbbe20918a22"
NEIGHBOURS = "0c9c884afb69a4cd386d0710044e37d858cb57dafc64abcb45adebadb837277a"
CELLS = "8843281a642608a78dc41f4ca812ccf672f475c2cb4818b618614695397235ee"
PIECES = "91300033fc4c0237093c265e5d435b7ce2307973d810112eb6c5419960dd082e"
WITH_TRACKING = "439a655e322d55835ac1aa643d98eec5826e6679af13a8bf5ebcfb2ead0799fc"
PIECE_RULES = "33b5bb444530f662a60a2d7473117aaba7054bdb95e4a4eddf88314596102e9d"
COLD = "named-first"
COUNT = 101


def check(ok, message):
    if not ok:
        raise ValueError(message)


# Reviewed #2555 changes. Word-edge ordinal, old answer, logical first
# answer. Both sides are independently pinned at 0.00001 px distance.
CORRECTIONS = {
    "named-rtl-1-652": [(0, 3, 0)],
    "named-rtl-2-652": [(3, 9, 6)],
    "named-rtl-3-652": [(0, 4, 0)],
    **{f"named-rtl-4-{w}": [(0, 3, 0)] for w in (183, 296, 380)},
    "named-rtl-4-652": [(3, 7, 4), (7, 16, 13)],
    "named-rtl-6-652": [(0, 3, 0)],
    "named-ltr-2-183": [(9, 24, 19)],
    **{f"plex-rtl-0-{w}": [(5, 13, 5)] for w in (296, 380)},
    "plex-rtl-0-652": [(2, 13, 5)],
    **{f"plex-rtl-1-{w}": [(7, 21, 17)] for w in (296, 380, 652)},
    "plex-rtl-4-183": [(3, 7, 4)],
    "plex-rtl-6-380": [(5, 12, 9)],
    "plex-rtl-6-652": [(5, 12, 9)],
    **{f"plex-rtl-7-{w}": [(3, 8, 5)] for w in (183, 296, 380)},
}


def restore_edges(body):
    seen = set()
    lines = []
    for line in body.splitlines(keepends=True):
        row = json.loads(line)
        key = row["key"]
        if key in CORRECTIONS:
            check(key not in seen, key)
            seen.add(key)
            measured = row["observed"]
            hits = measured["hits"]
            for index, before, after in CORRECTIONS[key]:
                check(hits[index] == after, f"{key} hit {index}")
                check(sorted(measured["sides"][index]) == [after, before], f"{key} adjacent hits")
                hits[index] = before
            old = json.dumps(hits, separators=(",", ":")).encode()
            line = re.sub(rb'"hits":\[[^]]*\]', b'"hits":' + old, line, count=1)
        lines.append(line)
    check(seen == CORRECTIONS.keys(), "incomplete edge controls")
    return b"".join(lines)


def original(path, pin=PIN, corrected=False):
    body = path.read_bytes()
    plain = re.sub(rb',"times":\[[\d.eE+,\-]*\](?:,"queries":\[[\d.eE+,\-]*\])?}\n', b',"times":[]}\n', body)
    if corrected:
        plain = restore_edges(plain)
    check(digest(plain) == pin, f"{path} differs from the original controls")
    return [json.loads(row) for row in traces(path)]


def face(cache):
    manifest = json.loads((HERE / "named-faces.json").read_bytes())
    spec = next(v for v in manifest["faces"] if v["family"] == "Noto Naskh Arabic"
                and v["weight"] == 400 and v["style"] == "normal")
    path = (cache / spec["file"]).resolve(strict=True)
    check(digest(path.read_bytes()) == spec["sha256"], "unexpected face")
    return path


def cold(wasm, native, cache, program, path, candidate, contexts):
    """One named paragraph per fresh process. Exclude transport and projection."""
    key, pin = ("naskh-context-atlas", CONTEXTS) if contexts else (COLD, PIN)
    host = original(wasm, pin)
    check(original(native, pin)[0]["key"] == host[0]["key"], "host order")
    row = next(r for r in host if r["key"] == key)
    rust = next(r for r in map(json.loads, traces(candidate)) if r["key"] == key)
    source = json.dumps(row, ensure_ascii=False).encode() + b"\n"
    data = {k: {"setup": [], "first": []} for k in ("wasm", "native", "rust")}
    font = face(cache)
    for n in range(COUNT):
        for name in (data if n % 2 == 0 else reversed(data)):
            if name == "rust":
                cmd = [program.resolve(strict=True), font, "--cold"]
                observed = subprocess.check_output(cmd, env=dict(os.environ, PATH=""), input=source)
                baseline = rust
            else:
                cmd = ["node", HERE / "arabic-lines.mjs", cache, "--cold"]
                if contexts:
                    cmd.append("--contexts")
                env = dict(os.environ, POSTEXT_ENGINE=name, POSTEXT_THREADS="1")
                observed = subprocess.check_output(cmd, env=env)
                baseline = row
            actual = json.loads(observed)
            check(actual["key"] == key and not difference(baseline["observed"], actual["observed"]),
                  f"{name} changed its first paragraph at sample {n}")
            if name == "rust" and "scripts" in rust:
                check(actual["scripts"] == rust["scripts"], "cold native script context")
            if name != "rust":
                if contexts:
                    check(actual["scripts"] == row["scripts"], "cold script context")
                check(actual["config"] == row["config"] and actual["markdown"] == row["markdown"], "cold input")
            setup, first = actual["cold" if name == "rust" else "times"]
            data[name]["setup"].append(setup)
            data[name]["first"].append(first)
    with path.open("x") as f:
        json.dump(data, f, separators=(",", ":"))
        f.write("\n")


def samples(values):
    check(len(values) == COUNT and all(type(n) in (float, int) and math.isfinite(n) and n >= 0
                                       for n in values), "invalid samples")
    return "/".join("%.5f" % sorted(values)[math.ceil(p * COUNT / 100) - 1] for p in (50, 95, 99))


def summary(rows):
    for k, row in rows.items():
        times = row["rust"]["times"]
        for metric in ("bytes", "requests", "times"):
            for stage in ("open", "compose", "edit"):
                samples(row["rust"][metric][stage])
        samples(times["first"])
        q = row["rust"]["queries"]
        for f in ("requests", "bytes"):
            samples(q[f])
        print(k, *[samples(row[host]["times"]) for host in ("wasm", "native")],
              *[samples(times[n]) for n in ("open", "compose", "edit")])
        print("  hit", q["count"], *[samples(row[host]["queries"]) for host in ("wasm", "native")],
              samples(q["time"]))


def compare(wasm, native, candidate, capture, pin, corrected, scripts):
    left, right = original(wasm, pin, corrected), original(native, pin, corrected)
    result = [json.loads(row) for row in traces(candidate)]
    errors, timing = [], {}
    counts = Counter()
    size = Counter()
    for a, b, r in zip(left, right, result, strict=True):
        name = a["key"]
        check(name == b["key"] == r["key"], "mismatched case")
        check(a["observed"].keys() == r["observed"].keys(), "missing checks")
        if scripts:
            for row in (a, r):
                check(len(row["scripts"]) == len(row["observed"]["glyphs"]), "missing glyph context")
                row["observed"]["scripts"] = row["scripts"]
        issues = []
        for field, expected in a["observed"].items():
            size[field] += len(expected)
            problem = difference(expected, r["observed"][field])
            if problem:
                issues.append([field, *problem])
                counts[field] += 1
        if issues:
            errors.append([name, issues])
        if capture and a["measure"]:
            pair = {}
            for host, obj in (("wasm", a), ("native", b)):
                pair[host] = {k: obj[k] for k in ("times", "queries")}
            pair["rust"] = r["cost"]
            check(r["cost"]["queries"]["count"] == len(a["observed"]["stops"]), "partial queries")
            timing[name] = pair
    print(len(result) - len(errors), "/", len(result), "fully matching")
    print("Different cases", dict(counts))
    print("Host records", dict(size))
    return {"count": len(result), "sizes": size, "failures": errors, "samples": timing}


def save(path, data):
    if path:
        with path.open("x") as f:
            json.dump(data, f, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
            f.write("\n")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--samples", type=Path)
    parser.add_argument("--cold", type=Path)
    parser.add_argument("--cache", type=Path)
    parser.add_argument("--program", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--edges", action="store_true")
    mode.add_argument("--piece-rules", action="store_true", help="compare language and breaker switches")
    mode.add_argument("--pieces", action="store_true", help="compare words that can break before a number")
    mode.add_argument("--cells", action="store_true", help="compare CJK cells on both page directions")
    mode.add_argument("--neighbours", action="store_true", help="compare neighbouring scripts and narrow numbers")
    parser.add_argument("--check-scripts", action="store_true", help="require a script tag or null for each glyph")
    mode.add_argument("--contexts", action="store_true", help="compare punctuation in mixed-script paragraphs")
    mode.add_argument("--divisions", action="store_true", help="compare Arabic lines with closed dashes and hyphens")
    parser.add_argument("--corrected-edges", action="store_true", help="check the 22 roundoff fixes in #2555")
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--with-tracking", action="store_true", help="use measured display run tracking on piece rules")
    args = parser.parse_args()
    if args.with_tracking and not args.piece_rules:
        parser.error("--with-tracking requires --piece-rules")
    if args.cold and not (args.cache and args.program):
        parser.error("--cold requires --program and --cache")
    if args.check_scripts and not (args.contexts or args.neighbours or args.cells or args.pieces or args.piece_rules):
        parser.error("--check-scripts needs --contexts, --neighbours, --cells, --pieces or --piece-rules")
    if args.neighbours and (args.samples or args.cold):
        parser.error("the neighbour controls have no timed samples")
    if (args.cells or args.pieces or args.piece_rules) and args.cold:
        parser.error("the cell and piece controls have no cold start samples")
    if args.divisions and args.cold:
        parser.error("--cold requires the original Arabic paragraphs")
    if args.edges and (args.samples or args.cold):
        parser.error('the edge controls have no timed samples')
    if args.corrected_edges and not args.edges:
        parser.error('--corrected-edges requires --edges')
    pin = next((value for flag, value in (
        (args.with_tracking, WITH_TRACKING),
        (args.piece_rules, PIECE_RULES), (args.pieces, PIECES), (args.cells, CELLS), (args.neighbours, NEIGHBOURS),
        (args.contexts, CONTEXTS), (args.divisions, DIVISIONS), (args.edges, EDGES),
    ) if flag), PIN)
    report = compare(args.wasm, args.native, args.rust, args.samples, pin, args.corrected_edges, args.check_scripts)
    timing = report.pop("samples")
    if timing:
        summary(timing)
    save(args.report, report)
    save(args.samples, timing)
    if args.cold:
        cold(args.wasm, args.native, args.cache, args.program, args.cold, args.rust, args.contexts)
        for key, row in json.loads(args.cold.read_bytes()).items():
            print(key, samples(row["setup"]), samples(row["first"]))
    if args.require and report["failures"]:
        raise SystemExit("paragraphs differ")


if __name__ == "__main__":
    main()
