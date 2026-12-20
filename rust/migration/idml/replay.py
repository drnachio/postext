"""Replay live 1.x tests and authored book controls without replacing a reference."""
import argparse
import base64
import collections
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import zipfile
from measure import BASELINE, PROGRAM, ROOT, compare, digest, read
from archive import verify as verify_delivery

MODES = {"auto": {}, "flow": {"layout": "flow"}, "pages": {"layout": "pages"},
         "review": dict(conditions="all", hiddenLayers="include", hiddenObjects="include",
                        pasteboard="include", nonPrinting="include", trackedChanges="reject", masterItems=True)}
PLAN = {"unplacedStories", "continuedParagraphs", "textOnPath", "threadEdited"}

STYLES = {"bodyText", "headings", "headingStyles", "paragraphStyles", "unorderedLists", "orderedLists"}
TYPOGRAPHY = set("""paragraphRules paragraphShading paragraphBorder spanColumns lastLineIndent
glyphScaling openTypeFeatures alignToSpine lastLineAlignment bodyIndent hyphenationSettings headingAlignment
quoteType bulletGlyph bulletCharacters numberFormat numberingExpression listType localOverrides""".split())
SETUP = {"page", "layout", "variables", "conditions", "direction"}
MEASURES = {"mixedPageSizes", "mixedMarginsComposed", "mixedMargins", "bleed", "slug",
            "baselineGrid", "masterItemsOff", "verticalStoryInFlow"}


def raw_asset(b):
    return {"length": len(b), "sha256": hashlib.sha256(b).hexdigest()}


def checked(path, expected):
    if digest(path) != expected:
        raise ValueError(f"{path} differs from its control")
    return str(path.resolve())


def mark_controls(folder):
    with (folder / "marks.ndjson").open("rb") as f:
        rows = sorted(set(f))
    fingerprint = hashlib.sha256(b"".join(rows)).hexdigest()
    pin = read(BASELINE / "marks.json")
    if len(rows) != pin["calls"] or fingerprint != pin["sha256"]:
        raise ValueError(f"{folder} has changed inline runs")
    return rows


def traces(left, right):
    pin = read(BASELINE / "import-traces.json")
    for folder in (left, right):
        if set(p.stem for p in folder.glob("*.json")) != set(pin):
            raise ValueError(f"unrecognized trace inventory in {folder}")
    for key, fingerprint in pin.items():
        for folder in (left, right):
            path = folder / (key + ".json")
            checked(path, fingerprint)
            record = read(path)
            if record["mutated"]:
                raise ValueError(f"{key} used an altered model")
            src = folder / (key + ".idml")
            with zipfile.ZipFile(src) as z:
                parts = {k: raw_asset(z.read(k)) for k in z.namelist()}
            payload = json.dumps(parts, ensure_ascii=False, separators=(",", ":")).encode()
            if hashlib.sha256(payload).hexdigest() != record["source"]:
                raise ValueError(f"{key} XML or binary member mismatch")
            fonts = [[name, checked(folder / (sha + ".bin"), sha)] for name, sha in record["fonts"]]
            links = [[name, uri, checked(folder / (sha + ".bin"), sha)]
                     for name, uri, sha in record["links"] if sha is not None]
        yield (key, dict(path=str(src.resolve()), policy=record["policy"], fonts=fonts, links=links),
               record["result"])


def authored(folder, delivery):
    verify_delivery(delivery)
    controls = [read(BASELINE / f"read-{k}.json")["fixtures"] for k in ("native", "wasm")]
    for name in controls[0]:
        for mode, opts in MODES.items():
            key = name + "." + mode
            for reference in controls:
                row = reference[name]
                src = checked(ROOT / row["source"], row["sha256"])
                expected = folder / (key + ".json")
                checked(expected, row["sections"][mode]["sha256"])
            pics = ROOT / "packages/postext-idml/corpus/pictures"
            supplied = [[name + ".png", "", str(pics / (name + ".png"))] for name in ("sea", "lamp")]
            yield key, dict(path=src, policy=opts, links=supplied if mode == "review" else []), read(expected)
    for i, member in enumerate(("Shop/Book.IDML", "Shop/older/Copy.idml")):
        key = f"doc{i}"
        info = dict(path=str((delivery / "wasm/shop.zip").resolve()), member=member, policy={})
        yield key, info, read(delivery / "wasm" / (key + ".json"))


def authored_project(args, key, host, row):
    model = args.delivery / "wasm" if key.startswith("doc") else args.documents
    checked(model / (key + ".json"), row["import"])
    ref = args.projects / host / (key + ".json")
    checked(ref, row["output"])
    return ref


def projects(args, controls):
    if args.projects is None:
        raise ValueError("project checks require the books.mjs output directory")
    pins = read(BASELINE / "packed.json")
    books = {host: read(BASELINE / ("books-" + host + ".json"))["fixtures"]
             for host in ("wasm", "native")}
    keys = set(key for key, _, _ in controls)
    for host in books.values():
        if keys != set(pins).union(host) or len(pins) + len(host) != len(controls):
            raise ValueError("project controls are incomplete")
    for key, info, _ in controls:
        for host in books:
            if key in pins:
                ref = args.projects / "packed" / host / (key + ".json")
                checked(ref, pins[key])
            else:
                ref = authored_project(args, key, host, books[host][key])
        yield key, info, read(ref)


def fields(stage, record, *, plan_only=False):
    if stage == "styles":
        report = record if plan_only else record["report"]
        config = {k: v for k, v in record["config"].items() if k in STYLES}
        # Only styles inferred from text have a mapping. The complete comparison
        # also covers heading designs generated during artwork placement.
        if not plan_only and "headingStyles" in config:
            mapped = [x for x in config.pop("headingStyles")
                      if any(row["target"].endswith(f" (heading style {x['id']})")
                             for row in report["styles"])]
            if mapped:
                config["headingStyles"] = mapped
        return dict(config=config,
                    styles=report["styles"],
                    findings=[f for f in report["findings"] if f["id"] in TYPOGRAPHY])
    if stage == "setup":
        rows = record["findings"] if plan_only else record["report"]["findings"]
        return dict(config={k: v for k, v in record["config"].items() if k in SETUP},
                    findings=[f for f in rows if f["id"] in MEASURES])
    if stage == "plan":
        # Visibility totals also count artwork encountered later during placement.
        rows = record["findings"] if plan_only else record["report"]["findings"]
        findings = [f for f in rows
                    if f["id"] in PLAN or f["id"].startswith("reader.")]
        return dict(layout=record["layout"], reason=record["reason"], findings=findings)
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("documents", type=Path)
    parser.add_argument("delivery", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--program", type=Path, default=PROGRAM.with_name("idml_replay"))
    parser.add_argument("--stage", default="plan")
    parser.add_argument("--match", default="")
    parser.add_argument("--projects", type=Path, help="directory with books.mjs wasm and native outputs")
    args = parser.parse_args()
    args.out.mkdir()
    marks = mark_controls(args.wasm)
    if marks != mark_controls(args.native):
        raise ValueError("the hosts differ on inline runs")
    (args.out / "marks.ndjson").write_bytes(b"".join(marks))
    controls = list(traces(args.wasm, args.native))
    controls.extend(authored(args.documents, args.delivery))
    if args.stage == "project":
        controls = list(projects(args, controls))
    records = {key: (source, ref) for key, source, ref in controls if args.match in key}
    if not records:
        raise ValueError("empty selection")
    requests = [json.dumps({"key": key, **src}) for key, (src, _) in records.items()]
    output = subprocess.run([args.program.resolve(), args.stage], text=True, check=True, env={"PATH": ""},
                            input="\n".join(requests) + "\n", cwd=args.out, stdout=subprocess.PIPE)
    if args.stage == "styles":
        for key, (_, record) in records.items():
            items = record["config"].get("headingStyles", [])
            mapped = fields("styles", record)["config"].get("headingStyles", [])
            for item in items:
                if item not in mapped:
                    print(f"{key} heading design from page placement: {item['name']}", file=sys.stderr)
    failures = {}
    counts = collections.Counter()
    for line in output.stdout.splitlines():
        key, value = json.loads(line)
        _, expected = records.pop(key)
        if args.stage == "book" and "files" in value:
            value["files"] = [[k, raw_asset(base64.b64decode(v, validate=True))] for k, v in value["files"]]
        if args.stage == "project" and "files" in value:
            value["files"] = {k: raw_asset(base64.b64decode(v, validate=True)) for k, v in value["files"].items()}
        got = (fields(args.stage, value, plan_only=True)
               if args.stage in ("plan", "setup", "styles") and "error" not in value else value)
        problems = list(compare(fields(args.stage, expected), got, key))
        if problems:
            failures[key] = problems
            for problem in problems:
                counts[problem.removeprefix(key + ".").split(".", 1)[0].split("[")[0].split(" ")[0]] += 1
        (args.out / (key + ".json")).write_text(json.dumps(value, ensure_ascii=False, indent=2))
    if records:
        raise ValueError(f"missing {len(records)} responses")
    for k, problems in list(failures.items())[:12]:
        print(k[:16], len(problems), problems[0][:180], file=sys.stderr)
    (args.out / "differences.json").write_text(json.dumps(failures, ensure_ascii=False, indent=2))
    print(json.dumps({"stage": args.stage, "cases": len(requests), "failed": len(failures),
                      "differences": sum(map(len, failures.values())), "byKey": counts.most_common(24)}))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
