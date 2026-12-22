"""Inspect marks, registration and output profiles alongside veraPDF XML."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET

import fitz


def check(ok, *info):
    if not ok:
        raise ValueError(info)


def archive(root):
    results = {}
    for flavour in ("1b", "2u", "3u", "4"):
        jobs = ET.parse(root / f"{flavour}.xml").findall(".//job")
        for job in jobs:
            name = Path(job.findtext("item/name"))
            token = name.parent.name, name.stem
            expected = "2u" if name.stem.endswith("-no-marks") else name.stem.split("-")[-1]
            check(token not in results and expected == flavour, token, flavour)
            report = job.find("validationReport")
            check(report.get("jobEndStatus") == "normal", token, "incomplete validation")
            check(report.get("profileName").upper().startswith(f"PDF/A-{flavour.upper()} "), token)
            rules = sorted({f'{q.get("clause")}#{q.get("testNumber")}'
                            for q in report.findall(".//rule") if q.get("status") == "failed"})
            check((report.get("isCompliant") == "true") == (not rules), token, rules)
            results[token] = rules
    return results


def profile(doc):
    intent = doc.xref_get_key(doc.pdf_catalog(), "OutputIntents")[1]
    result = {}
    for num in re.findall(r"(\d+) 0 R", intent):
        subtype = doc.xref_get_key(int(num), "S")[1]
        ref = int(doc.xref_get_key(int(num), "DestOutputProfile")[1].split()[0])
        icc = doc.xref_stream(ref)
        check(icc[36:40] == b"acsp", "ICC signature")
        result[subtype] = [icc[16:20].decode().strip(), sha256(icc).hexdigest()]
    return result


def near(a, b):
    return len(a) == len(b) and all(abs(x-y) < 0.0001 for x, y in zip(a, b))


def strokes(page):
    # Eight 5 mm marks. The inner end is at the bleed edge and the
    # centreline is at trim. Use absolute points in the drawn page.
    mm = 72 / 25.4
    left, top, right, bottom = page.trimbox
    check(near(page.bleedbox, (left-3*mm, top-3*mm, right+3*mm, bottom+3*mm)), "bleed")
    expected = []
    for x, sx in [(left, -1), (right, 1)]:
        for y, sy in [(top, -1), (bottom, 1)]:
            expected.extend([(x+3*sx*mm, y, x+8*sx*mm, y), (x, y+3*sy*mm, x, y+8*sy*mm)])
    for path in page.get_drawings():
        if path["type"] != "s":
            continue
        ((op, a, b),) = path["items"]
        check(op == "l" and path["width"] == 0.25, path)
        matches = [v for v in expected if near((*a, *b), v) or near((*b, *a), v)]
        check(len(matches) == 1, a, b, expected)
        expected.remove(matches[0])
    check(not expected, expected)


def inspect(path):
    with fitz.open(path) as doc:
        check(len(doc) == 1, path, len(doc))
        page = doc[0]
        check(near((page.trimbox.width, page.trimbox.height), (176, 224)), path, page.trimbox)
        names = re.findall(rb"/(\S+)\s+CS\s+1\s+SCN\b", page.read_contents())
        n = len(names)
        ink = []
        for name in set(names):
            kind, ref = doc.xref_get_key(page.xref, "Resources/ColorSpace/" + name.decode())
            check(kind == "xref", path, kind, ref)
            obj = doc.xref_object(int(ref.split()[0]))
            check("/Separation /All" in obj, path, obj)
            ink.append(obj)
        profiles = profile(doc)
        if path.stem.endswith("-no-marks"):
            check(not ink and not n, path, n)
            return "absent", profiles
        check(n == 8 and len(ink) == 1, path, n, ink)
        strokes(page)
        cs = re.search(r"/Separation /All /(\w+)", ink[0])[1]
        channels = {"DeviceCMYK": ("0 0 0 0", "1 1 1 1"), "DeviceRGB": ("1 1 1", "0 0 0")}[cs]
        compact = " ".join(ink[0].split())
        for field in ["/FunctionType 2", "/Domain [ 0 1 ]", "/N 1",
                      f"/C0 [ {channels[0]} ]", f"/C1 [ {channels[1]} ]"]:
            check(field in compact, path, field, compact)
        return cs, profiles


def main(args):
    validations = archive(args.validation)
    output = {}
    prior = json.loads(args.before.read_text()) if args.before else {}
    hosts = ("wasm", "native", "rust-wasm", "rust-native")
    controls = dict(zip(hosts, args.compare_content, strict=True)) if args.compare_content else {}
    for host in hosts:
        folder = getattr(args, host.replace("-", "_"))
        result = {}
        for case in json.loads((folder / "results.json").read_text()):
            key = case["id"]
            mode, kind = key.split("-", 1)
            press = mode in ("cmyk", "pdfx4")
            check(key not in result, key)
            path = folder / (key+".pdf")
            is_archive = kind != "default"
            failures = validations.pop((folder.name, key)) if is_archive else None
            alternate, profiles = inspect(path)
            check(path.stat().st_size == case["size"], path)
            check(("/GTS_PDFX" in profiles) == (mode == "pdfx4"), profiles)
            check(("/GTS_PDFA1" in profiles) == is_archive, profiles)
            for space, _ in profiles.values():
                check(space == ("CMYK" if press else "RGB"), key, space)
            samples = sorted(case["ms"])
            check(len(samples) == (101 if kind == "2u" else 0), key)
            # p50, p95 and p99 by nearest rank on 101 samples.
            row = dict(input=sha256(json.dumps(case["config"], sort_keys=True).encode()).hexdigest(),
                       alternate=alternate, profiles=profiles, warnings=case["warnings"],
                       bytes=case["size"], sha256=sha256(path.read_bytes()).hexdigest(),
                       ms=[samples[i] for i in (50, 95, 99)] if samples else [],
                       failures=failures)
            if args.before:
                before = prior[host][key]
                for field in ("input", "profiles", "warnings"):
                    check(before[field] == row[field], host, key, field)
                if not before["failures"]:
                    check(before["sha256"] == row["sha256"], host, key, "changed passing file")
            if controls:
                old_path = controls[host] / path.name
                if prior:
                    check(sha256(old_path.read_bytes()).hexdigest() == prior[host][key]["sha256"], host, key)
                with fitz.open(old_path) as old, fitz.open(path) as new:
                    check(len(old) == 1 and old[0].read_contents() == new[0].read_contents(),
                          host, key, "changed page operators")
            if args.require:
                expected = "absent" if kind == "no-marks" else "DeviceRGB" if is_archive and not press else "DeviceCMYK"
                check(not failures and alternate == expected, host, key, alternate, failures)
            result[key] = row
        check(len(result) == 20, host)
        check(sum(v["failures"] is not None for v in result.values()) == 16, host)
        print(host, sum(bool(v["failures"]) for v in result.values()), "failed", result["rgb-2u"]["ms"])
        output[host] = result
    check(not validations, validations)
    for key in output["wasm"]:
        check(len({h[key]["input"] for h in output.values()}) == 1, key)
        for left, right in [("wasm", "native"), ("rust-wasm", "rust-native")]:
            for field in ["warnings", "profiles", "alternate", "failures"]:
                check(output[left][key][field] == output[right][key][field], key, field)
        check(output["rust-wasm"][key]["sha256"] == output["rust-native"][key]["sha256"], key)
    if args.output:
        with args.output.open("x") as f:
            print(json.dumps(output, separators=(",", ":"), ensure_ascii=False), file=f)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("validation", "wasm", "native", "rust_wasm", "rust_native"):
        p.add_argument(name, type=Path)
    p.add_argument("--before", type=Path)
    p.add_argument("--compare-content", nargs=4, type=Path, help="Four original PDF folders in host order")
    p.add_argument("--output", type=Path)
    p.add_argument("--require", action="store_true")
    main(p.parse_args())
