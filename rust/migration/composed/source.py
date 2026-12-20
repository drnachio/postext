"""Compare both Markdown entry points with immutable host traces."""
import json
from argparse import ArgumentParser
from collections import Counter
from pathlib import Path
import subprocess
from compare import difference
from verify import BASE, digest, traces, verify


def cases(out, controls, stories=None):
    verify(out, out.name)
    assert digest(controls.read_bytes()) == (BASE / "fences.sha256").read_text().strip()
    inputs = {x["key"]: x for x in map(json.loads, traces(out / "inputs.ndjson"))}
    if stories:
        assert digest(stories.read_bytes()) == (BASE / "stories.sha256").read_text().strip()
        inputs.update({x["key"]: x for x in map(json.loads, traces(controls)) if "config" in x})
        for row in map(json.loads, traces(stories)):
            original = inputs.get(row["key"], row)
            yield ({k: original[k] for k in ["key", "markdown", "config"]},
                   {"chapter": {k: row[k] for k in ["warnings", "looks", "trace"]}})
        return
    for ref in map(json.loads, traces(controls)):
        row = inputs.get(ref["key"], ref)
        req = {key: row[key] for key in ["key", "markdown", "config"]}
        raw = dict(ref["parsed"], blocks=ref["blocks"], issues=ref["issues"], offset=0)
        yield req, {"raw": raw, "chapter": ref["chapter"]}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("controls", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--stories", type=Path)
    opt = parser.parse_args()
    pairs = list(cases(opt.out, opt.controls, opt.stories))
    raw = "".join(json.dumps(req, ensure_ascii=False) + "\n" for req, _ in pairs)
    result = subprocess.run([opt.binary], input=raw.encode(), stdout=subprocess.PIPE, check=True)
    total = Counter()
    failures = []
    for (req, ref), line in zip(pairs, result.stdout.split(b"\n")[:-1], strict=True):
        got = json.loads(line)
        for group in ref:
            for field, value in ref[group].items():
                name = group + "." + field
                total[name] += len(value) if isinstance(value, list) else 1
                diff = difference(value, got[group].get(field))
                if diff:
                    path, left, right = diff
                    failures.append([req["key"], name, path, left, right])
    print(len(pairs), "documents", dict(total))
    if opt.report:
        opt.report.write_text(json.dumps(failures, ensure_ascii=False, indent=2))
    print("Divergent projections", dict(Counter(x[1] for x in failures)))
    for key, name, path, left, right in failures[:14]:
        print(key[-53:], name, path, str(left)[:75], "/", str(right)[:75])
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
