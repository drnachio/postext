"""Check native part openings against the preserved pair of 1.x traces."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
import math
import re

PIN = "771b63120c006d50c207d0a19ce37435829837f3ddef0e3ec68478a80ea8996d"


EXTRA = "8af307bba1ff0546f150268431c2290b5cd6ac66869683f59db01b7748b737c0"
EXTENDED = "37fae9ce949fb7593be7961dd32c08dde5a9303f82d5d2bdb8082688c682d228"


def records(path, check=False):
    data = path.read_bytes()
    if check:
        # Keep the entire row except the measured time array at the end.
        body = re.sub(rb',"times":\[[0-9eE.,+\-]*\]}\n', b',"times":[]}\n', data)
        rows = body.splitlines(keepends=True)
        assert hashlib.sha256(b"".join(rows[:69])).hexdigest() == PIN, path
        assert hashlib.sha256(rows[69]).hexdigest() == EXTRA, path
        if len(rows) > 70:
            assert hashlib.sha256(b"".join(rows[70:])).hexdigest() == EXTENDED, path
    rows = [json.loads(row) for row in data.splitlines()]
    result = {r["key"]: r for r in rows}
    assert len(result) == len(rows) and len(rows) in {70, 128}
    return result


def compare(x, y, field):
    if isinstance(x, list) and isinstance(y, list):
        if len(x) != len(y):
            return [field + "/length", len(x), len(y)]
        for n, (a, b) in enumerate(zip(x, y, strict=True)):
            found = compare(a, b, field + "/" + str(n))
            if found:
                return found
    elif isinstance(x, (float, int)) and isinstance(y, (float, int)):
        if not math.isclose(x, y, rel_tol=0, abs_tol=1e-8):
            return [field, x, y]
    elif x != y:
        return [field, x, y]
    return None


def costs(row):
    result = {}
    for key, raw in row.items():
        data = sorted(raw)
        assert len(data) == 101
        result[key] = [round(data[i], 6) for i in (50, 95, 99)]
    return result


def timings(control, addon, native):
    selected = {}
    for key, row in control.items():
        if not row["measure"] or not row["times"] or not native[key].get("cost", {}).get("work"):
            continue
        detail = native[key]["cost"]
        assert len(detail["work"]) == 101
        selected[key] = {
            "hostBuildMs": costs({"wasm": row["times"], "addon": addon[key]["times"]}),
            "nativeMs": costs(detail["times"]),
            "requests": costs(detail["requests"]),
            "requestedBytes": costs(detail["bytes"]),
            "damageMeasuredComposedReused": sorted(set(map(tuple, detail["work"]))),
        }
    return selected


def signature(row):
    # Pin every measured field on known differences, tolerating only
    # sub-micro-pixel arithmetic noise between native release targets.
    def normalized(value):
        if isinstance(value, list):
            return [normalized(v) for v in value]
        if isinstance(value, dict):
            return {k: normalized(v) for k, v in value.items()}
        if isinstance(value, float):
            return round(value, 6) or 0
        return value

    return hashlib.sha256(json.dumps(normalized(row), sort_keys=True).encode()).hexdigest()

DIFFERENCES = {
    # Untyped bleed, nonfinite in the original. The typed crop case must match.
    "trim": "694aab2675700d1168e981b4f22cc280c8f5abfde2647b02c3a89b2f42a1c101",
    # The 1.x fallback is horizontal. Rust supports both vertical directions.
    "vertical-lr": "0d78a9d7e7ef41f8097b64e549a2e86501ddae7d664fd4aa5bb654c005c6e8f8",
}


def main():
    parser = ArgumentParser()
    parser.add_argument("wasm", type=Path)
    parser.add_argument("addon", type=Path)
    parser.add_argument("rust", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--require", action="store_true")
    parser.add_argument("--check-reviewed", action="store_true", help="require the extended run and exact known differences")
    args = parser.parse_args()
    control = records(args.wasm, True)
    addon = records(args.addon, True)
    native = records(args.rust)
    assert list(control) == list(addon) == list(native)
    mismatches, complete, diagnostics = [], [], {}
    counts, matches = Counter(), Counter()
    for key, row in control.items():
        if key == "columns":
            # "triple" is outside LayoutType. Preserve this cross-host
            # divergence separately from valid opener layout results.
            assert row["observed"] == addon[key]["observed"]
            assert list(map(len, row["observed"]["columns"])) == [2, 2, 1, 2]
            assert native[key]["error"] == "unknown page layout triple"
            continue
        old, new = row["observed"], native[key]["observed"]
        assert old == addon[key]["observed"]
        assert old.keys() == new.keys()
        initial = len(mismatches)
        for k, sequence in old.items():
            counts[k] += len(sequence)
            finding = compare(sequence, new[k], k)
            if finding:
                mismatches.append([key, *finding])
            else:
                matches[k] += 1
        if initial == len(mismatches):
            complete.append(key)
        if native[key]["issues"]:
            diagnostics[key] = native[key]["issues"]
    expected = Counter(area=215, columns=215, folio=215, blank=215, parts=64, design=65,
                       footer=215, lines=290, markers=99, source=286)
    if len(control) == 128:
        expected.update(area=161, columns=161, folio=161, blank=161, parts=41, design=41,
                        footer=161, lines=346, markers=45, source=346)
    assert counts == expected
    print("Fully matched", len(complete), "/", len(control) - 1, "plus 1 invalid input discrepancy, cases with findings", len(diagnostics))
    print("Cases matching each field", {k: matches[k] for k in counts})
    report = dict(invalid={"columns": native["columns"]["error"]}, controls=counts, matching=matches, complete=complete, firstByField=mismatches,
                  nativeDiagnostics=diagnostics, costs=timings(control, addon, native))
    if args.report:
        with args.report.open("x") as f:
            print(json.dumps(report, ensure_ascii=False, indent=2), file=f)
    if args.check_reviewed:
        assert len(control) == 128
        assert {k for k, *_ in mismatches} == DIFFERENCES.keys()
        assert diagnostics == {"sources": ["missing-glyphs"]}, diagnostics
        for key, digest in DIFFERENCES.items():
            assert signature(native[key]["observed"]) == digest, key
    if args.require:
        assert not mismatches, mismatches[:3]


if __name__ == "__main__":
    main()
