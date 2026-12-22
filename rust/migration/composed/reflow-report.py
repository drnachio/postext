"""Verify every continuous-flow sample before reporting elapsed time."""
from argparse import ArgumentParser
import json
from math import ceil, isfinite
from pathlib import Path
import re


def check(ok, detail):
    if not ok:
        raise ValueError(detail)


def summary(folder, key, pages, samples, previous, tails, resume):
    path = folder / f"{key}-{pages}.json"
    data = json.loads(path.read_text())
    check((data["key"], data["pages"], data["rounds"]) == (key, pages, samples), path)
    folios = key.startswith("folio")
    wide = key.startswith("tail") or folios
    start = {"tail-front": 0, "tail-back": pages - 1, "folio-back": pages - 1,
             "folio-total": 0}.get(key, pages // 2)
    retained = previous is not None and not wide
    resumed = wide and previous is not None and (tails or resume or folios and key != "folio-total")
    check(len(data["work"]) == (2 if wide else 1), path)
    for work in data["work"]:
        count = pages + int(wide and not work["removed"])
        damage = count - start if wide else {"two": 2, "settle": 12}.get(key, 1)
        expected = dict(reflow="region" if retained else "publication",
                        parse=1, measured=1, passes=1, events=damage if retained or resumed else count,
                        shared=count - damage, composed=damage, damage=damage)
        check(all(work[k] == v for k, v in expected.items()), (path, expected, work))
        if tails or resumed or folios:
            per_page = 8 if key.endswith("-columns") else 4
            touched = per_page * (pages - start if resumed else pages)
            check(work["paragraphs"] == touched - int(resumed), (path, touched, work))
        elif retained:
            check(work["paragraphs"] < 64, path)
        elif not previous:
            check(2*work["paragraphs"] == pages * {"one": 6, "two": 7, "columns": 14, "tail": 8, "settle": 8}[key] - 2*int(key == "settle"), path)

    def percentiles(series):
        check(len(series) == samples and all(isfinite(x) and x >= 0 for x in series), path)
        ordered = sorted(series)
        return [ordered[ceil(samples * p / 100) - 1] for p in (50, 95, 99)]

    check(all(0 <= first <= edit + 0.000002 for first, edit in zip(data["first"], data["ms"]["edit"])), path)
    result = dict(key=key, pages=pages, samples=samples, work=data["work"], first=percentiles(data["first"]))
    for metric in ("ms", "requests", "bytes"):
        values = data[metric]
        [cold] = values["compose"]
        result[metric] = dict(compose=cold, edit=percentiles(values["edit"]), preview=percentiles(values["preview"]))
    log = path.with_suffix(".log")
    if log.exists():
        peak = re.search(r"(\d+)\s+maximum resident set size", log.read_text())
        if peak:
            result["peakResidentBytesMacOS"] = int(peak.group(1))
    return result


def checked(packet, keys, samples):
    if packet is None:
        return None
    data = json.loads(packet.read_text())
    check(data["samples"] == samples and data["warmups"] == 5, packet)
    check([(r["key"], r["pages"]) for r in data["rows"]] == keys, packet)
    return data["rows"]


def main():
    parser = ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("sessions", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--prior", type=Path, help="first session result before retaining flow")
    parser.add_argument("--hosts", type=Path, nargs=2, metavar=("WASM", "NATIVE"))
    parser.add_argument("--smoke", action="store_true")
    cases = parser.add_mutually_exclusive_group()
    cases.add_argument("--tails", action="store_true")
    cases.add_argument("--settle", action="store_true")
    cases.add_argument("--folios", action="store_true")
    cases.add_argument("--resume", action="store_true", help="verify the original four cases after #2583")
    args = parser.parse_args()
    check(not args.resume or args.prior is not None, "pass the #2580 session result with --prior")
    sizes = [32 if args.settle else 8] if args.smoke else [100, 500, 1000, 5000]
    samples = 3 if args.smoke else 101
    matrix = ("tail-front", "tail", "tail-back", "tail-columns") if args.tails else ("one", "two", "columns", "tail")
    if args.settle:
        matrix = ("settle",)
    if args.folios:
        matrix = ("folio", "folio-back", "folio-columns", "folio-total")
    keys = [(k, n) for n in sizes for k in matrix]
    sessions = checked(args.sessions, keys, samples)
    if args.folios:
        for record in sessions:
            check(all(len(x["fields"]) == 64 for x in record["controls"]), record["key"])
        if not args.smoke:
            root = Path(__file__).resolve().parents[1] / "results/composed"
            earlier = json.loads((root / "tail-session-after.json").read_text())["rows"]
            by_input = {(r["key"], r["pages"]): r["controls"] for r in earlier}
            for record in sessions:
                key = record["key"].replace("folio", "tail").replace("-total", "-back")
                controls = [{k: v for k, v in side.items() if k != "fields"} for side in record["controls"]]
                check(controls == by_input[key, record["pages"]], "body moved after adding running matter")
    if args.tails and not args.smoke:
        old = Path(__file__).resolve().parents[1] / "results/composed/reflow-session-after.json"
        pinned = [r["controls"] for r in json.loads(old.read_text())["rows"] if r["key"] == "tail"]
        check([r["controls"] for r in sessions if r["key"] == "tail"] == pinned, "changed #2580 controls")
    before = checked(args.prior, keys, samples)
    hosts = []
    for path, mode in zip(args.hosts or [], ("wasm", "native")):
        check(json.loads(path.read_text())["engine"] == mode, path)
        hosts.append(checked(path, keys, samples))
    out = []
    for i, (key, pages) in enumerate(keys):
        sample = sessions[i]
        for host in hosts + ([before] if before else []):
            check(sample["controls"] == host[i]["controls"], (key, pages, "host page or source mismatch"))
        record = summary(args.folder, key, pages, samples, args.prior, args.tails, args.resume)
        # Compare work on both directions independently. The edit can add
        # or remove a final page even when every earlier page is unchanged.
        for w in sample["work"]:
            stats = w["statistics"]
            check(any((r["reflow"], r["paragraphs"], r["shared"], r["composed"]) ==
                      (w["reflow"], stats["reusedParagraphs"], stats["reusedPages"], stats["composedPages"])
                      for r in record["work"]), (key, pages, w))
        print(key, pages, record["ms"]["edit"], record["bytes"]["edit"][0])
        out.append(record)
    with args.output.open("x") as f:
        print(json.dumps(out, indent=2), file=f)


if __name__ == "__main__":
    main()
