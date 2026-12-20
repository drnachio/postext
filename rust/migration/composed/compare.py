"""Check the first divergence in every resolved query against the pinned hosts."""
from argparse import ArgumentParser
from collections import Counter
import json
import math
from pathlib import Path
import subprocess
from verify import verify, traces


def difference(a, b, where=""):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(a.keys() | b.keys()):
            if k not in a or k not in b:
                return where + "/" + k, a.get(k, "<omitted>"), b.get(k, "<omitted>")
            result = difference(a[k], b[k], where + "/" + k)
            if result:
                return result
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return where + "/length", len(a), len(b)
        for k, (left, right) in enumerate(zip(a, b)):
            result = difference(left, right, f"{where}/{k}")
            if result:
                return result
    elif type(a) in (float, int) and type(b) in (float, int):
        if not math.isclose(a, b, rel_tol=0, abs_tol=1e-8):
            return where, a, b
    elif a != b or type(a) is not type(b):
        return where, a, b


def cases(out):
    verify(out, out.name)
    expected = map(json.loads, traces(out / "expected.ndjson"))
    for data, ref in zip(map(json.loads, traces(out / "inputs.ndjson")), expected, strict=True):
        assert data["key"] == ref["key"]
        yield ref["key"], data["config"], ref["projection"]
    for i, row in enumerate(map(json.loads, traces(out / "probes.ndjson"))):
        yield f"probe-{i}", row["config"], row["reference"]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--report", type=Path)
    opt = parser.parse_args()
    context = json.loads((opt.out / "context.json").read_bytes())
    corpus = list(cases(opt.out))
    source = []
    for key, config, ref in corpus:
        queries = [{k: entry[k] for k in ("id", "options")} for entry in ref["values"]]
        source.append(json.dumps(dict(context=context, config=config, queries=queries)))
    result = subprocess.run([opt.binary], input="\n".join(source) + "\n", encoding="utf-8",
                            stdout=subprocess.PIPE, check=True)
    total = Counter()
    missed = Counter()
    failures = []
    details = set()

    def compare(group, case, a, b):
        total[group] += 1
        delta = difference(a, b)
        if delta:
            path, left, right = delta
            missed[group] += 1
            failures.append([group, case, path, left, right])
            if (group, path) not in details and len(details) < 20:
                print(group, case[-58:], path, str(left)[:65], "/", str(right)[:65])
                details.add((group, path))

    for (key, _, ref), got in zip(corpus, map(json.loads, result.stdout.split("\n")[:-1]), strict=True):
        compare("warnings", key, ref["warnings"], got["warnings"])
        compare("labels", key, ref["labels"], got["labels"])
        for r, s in zip(ref["values"], got["values"], strict=True):
            assert (r["id"], r["options"]) == (s["id"], s["options"])
            case = f"{key}/{r['id']}/{r['options'].get('parity', '-')}"
            group = "expanded" if r["options"].get("modules") else "templates"
            compare(group, case, r["value"], s["value"])
            for part in ["geometry", "order"]:
                compare(part, case, r[part], s[part])
    diagnostics = Path(__file__).resolve().parents[1] / "baseline/composed/diagnostics.ndjson"
    checks = list(map(json.loads, traces(diagnostics)))
    rows = (json.dumps(dict(context=context, queries=[], config=r["config"], resources=r["resources"])) for r in checks)
    result = subprocess.run([opt.binary], input="\n".join(rows) + "\n", encoding="utf-8",
                            stdout=subprocess.PIPE, check=True)
    for i, (check, got) in enumerate(zip(checks, map(json.loads, result.stdout.split("\n")[:-1]), strict=True)):
        compare("diagnostics", f"invalid-{i}", check["warnings"], got["warnings"])
    if opt.report:
        opt.report.write_text(json.dumps(failures, ensure_ascii=False) + "\n")
    for group, n in total.items():
        print(f"{group} {n-missed[group]}/{n} match")
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
