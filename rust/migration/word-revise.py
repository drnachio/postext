"""Exchange Word reviews between command implementations in isolated directories.

The original commands and edited fixtures are kept. Compare the public edit
records, dry-run diff, persisted bytes and repeat behavior independently.
No operation addresses a user's project or modifies a source fixture.
"""
import argparse
import collections
import io
import json
import os
from pathlib import Path
import subprocess
import time
import zipfile

TEXT = "# The watch\n\nCafé and a quiet sky.\n\n🌍 All around.\n\nThe last light."
MANIFEST = {"version": 2, "configVersion": 29, "id": "review", "name": "The watch",
            "locale": "en", "chapters": [{"file": "night.md", "title": "The watch"}]}


def cli(exe, host, root, *args):
    env = {"PATH": ""} if host == "rust" else {**os.environ, "POSTEXT_ENGINE": host}
    start = time.perf_counter_ns()
    offline = ["--offline"] if args[0] == "docx" else []
    run = subprocess.run([exe, *args, "--json", *offline], env=env, cwd=root, capture_output=True)
    wall = (time.perf_counter_ns() - start) / 1e6
    try:
        data = json.loads(run.stdout)
    except ValueError:
        raise RuntimeError((root, args, run.stderr[:400], run.stdout[:200])) from None
    if data["exitCode"] != run.returncode:
        raise ValueError(f"{root} inconsistent exit status")
    return data, wall


def archive(members):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as z:
        for name, data in members.items():
            z.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED)
    return out.getvalue()


def read_archive(path):
    with zipfile.ZipFile(path) as z:
        assert len(z.namelist()) == len(set(z.namelist())) and not z.testzip()
        return {name: z.read(name) for name in z.namelist()}


def generate(args):
    out = args.output.resolve()
    out.mkdir()
    exe = args.executable.resolve(strict=True)
    (out / "night.md").write_bytes(TEXT.encode())
    for design in ("semantic", "formatted", "facsimile"):
        path = out / (design + ".docx")
        data, _ = cli(exe, args.host, out, "docx", "night.md", "--variant", design,
                      "--no-embed-fonts", "-o", path.name)
        assert data["ok"], data
        original = read_archive(path)
        key = "word/document.xml"
        for variant, edits in [("single", [(b"quiet", b"bright")]),
                               ("double", [(b"quiet", b"bright"), (b"last", b"late")])]:
            changed = original.copy()
            for src, dst in edits:
                assert changed[key].count(src) == 1, (design, src, changed[key].count(src))
                changed[key] = changed[key].replace(src, dst)
            (out / f"{design}-{variant}.docx").write_bytes(archive(changed))
    print("3 original exports and 6 edited returns")


def book(root, shape, raw):
    if shape == "loose":
        path = root / "night.md"
        path.write_bytes(raw)
        return path, lambda: path.read_bytes()
    members = {"night.md": raw, "preset.json": json.dumps(MANIFEST).encode(),
               "resources/extra.bin": b"attachment\x00", "translations/it.md": b"Ciao\r\n"}
    if shape == "folder":
        path = root / "book"
        for name, data in members.items():
            (path / name).parent.mkdir(exist_ok=True, parents=True)
            (path / name).write_bytes(data)

        def read():
            for name in members.keys() - {"night.md"}:
                assert (path / name).read_bytes() == members[name]
            return (path / "night.md").read_bytes()
    else:
        path = root / "book.postext"
        prefix = "enclosed/" if shape == "wrapped" else ""
        files = {prefix + k: v for k, v in members.items()}
        path.write_bytes(archive(files))

        def read():
            after = read_archive(path)
            assert after.keys() == files.keys(), sorted(after)
            for name in files.keys() - {prefix + "night.md"}:
                assert after[name] == files[name]
            return after[prefix + "night.md"]
    return path, read


def project(data):
    return {k: data[k] for k in ("ok", "exitCode", "variant", "writer", "exportId", "edits",
                                  "comments", "notes", "files", "diff", "warnings", "error") if k in data}


def record(args):
    exe = args.executable.resolve(strict=True)
    out = args.output.resolve()
    out.mkdir()
    inputs = args.inputs.resolve(strict=True)
    timings = []
    total = 0
    for design in ("semantic", "formatted", "facsimile"):
        for name, shape, source, variant in [
                ("plain", "loose", TEXT, "single"),
                ("folder", "folder", TEXT, "double"),
                ("zip", "bundle", TEXT, "double"),
                ("enclosed", "wrapped", TEXT, "single"),
                ("bom", "loose", "\ufeff" + TEXT, "single"),
                ("conflict", "folder", TEXT.replace("quiet", "stormy"), "double"),
                ("rebase", "bundle", "Intro\n\n" + TEXT, "double"),
                ("unchanged", "folder", TEXT, "")]:
            case = f"{design}-{name}"
            if args.case and case not in args.case:
                continue
            root = out / case
            root.mkdir()
            review = inputs / (design + ("-" + variant if variant else "") + ".docx")
            raw = source.encode()
            target, read = book(root, shape, raw)
            before = target.read_bytes() if target.is_file() else None
            cmd = ["import-docx", str(review), target.name]
            samples = []
            first = None
            for _ in range(args.samples):
                dry, ms = cli(exe, args.host, root, *cmd, "--dry-run")
                samples.append([ms, dry["timings"].get("edits")])
                if first is None:
                    first = project(dry)
                assert first == project(dry)
            assert read() == raw
            if before is not None:
                assert target.read_bytes() == before
            applied, _ = cli(exe, args.host, root, *cmd)
            after = read()
            repeated, _ = cli(exe, args.host, root, *cmd, "--dry-run")
            assert read() == after
            assert not list(root.rglob(".postext-review-*"))
            observations = dict(dry=first, applied=project(applied), repeated=project(repeated),
                                source=after.decode())
            (out / (case + ".json")).write_text(json.dumps(observations, ensure_ascii=False, indent=2))
            timings.append(dict(id=case, samples=samples))
            total += 1
            if name in {"plain", "conflict", "bom"}:
                print(case, dry["exitCode"], applied["exitCode"], repeated["exitCode"],
                      len(dry.get("edits", [])), flush=True)
    assert total
    (out / "timings.json").write_text(json.dumps(dict(host=args.host, times=timings)))
    print(total, "cases")


def resource_cases(args):
    """Use external-font Lantern exports from word-command.py, untouched
    except for the four substitutions in visible document XML."""
    exe = args.executable.resolve(strict=True)
    inputs = args.inputs.resolve(strict=True)
    out = args.output.resolve()
    out.mkdir()
    original = read_archive(inputs / "lantern.postext")
    reports = []
    for design in ("semantic", "formatted", "facsimile"):
        parts = read_archive(inputs / f"lantern-{design}-external.docx")
        xml = parts["word/document.xml"]
        for before, after in [(b"door.", b"steps."), (b"Winter", b"Autumn"), (b"17:00", b"18:15"),
                              (b"was lit.", b"was on.")]:
            assert xml.count(before) == 1, (design, before)
            xml = xml.replace(before, after)
        parts["word/document.xml"] = xml
        review = out / (design + ".docx")
        review.write_bytes(archive(parts))
        for mode in ["home", "packed", "conflict", "deleted", "edition", "inherited", "local", "merge", "loose", "relative"]:
            case = f"{design}-{mode}"
            if args.case and case not in args.case:
                continue
            root = out / case
            root.mkdir()
            members = original.copy()
            config = json.loads(members["preset.json"])
            figure, table = config["resources"]
            # The review source stays frozen. Only our local copy changes.
            locale = "en"
            if mode == "conflict":
                table["table"]["model"]["rows"][1][0]["content"] = "Cold"
                figure["caption"] = "At home."
            if mode == "deleted":
                del table["table"]["model"]["rows"][1:]
            if mode in {"edition", "inherited", "local", "merge"}:
                if mode != "local":
                    locale = "es"
                entry = {"id": "lantern", "caption": figure["caption"]}
                overrides = [entry]
                if mode == "edition":
                    overrides.append({"id": "hours", "table": table["table"]})
                if mode == "inherited":
                    overrides = []
                config["localized"] = {locale: {"name": "La lámpara", "resources": overrides}}
            if mode == "merge":
                figure["caption"] = "The original, uncorrected title"
                table["table"]["model"]["rows"][1][0]["content"] = "In Winter"
            indent = "\t" if mode == "local" else 2
            members["preset.json"] = (json.dumps(config, indent=indent, ensure_ascii=False) + "\n").encode()
            if mode == "packed":
                path = root / "edition.postext"
                path.write_bytes(archive(members))

                def read():
                    content = read_archive(path)
                    for key in members.keys() - {"preset.json"}:
                        assert content[key] == members[key], key
                    return content["preset.json"]
            else:
                path = root / "edition"
                for key, value in members.items():
                    (path / key).parent.mkdir(parents=True, exist_ok=True)
                    (path / key).write_bytes(value)
                if mode in {"loose", "relative"}:
                    if mode == "relative":
                        figure["file"] = "lantern.svg"
                    (path / "preset.json").unlink()
                    meta = path / "resources/resources.json"
                    meta.write_text(json.dumps(config["resources"], indent=2, ensure_ascii=False))
                    path = path / "chapters"
                else:
                    meta = path / "preset.json"
                read = meta.read_bytes

            before = read()
            cmd = ["import-docx", str(review), str(path.relative_to(root)), "--locale", locale]
            if mode in {"loose", "relative"}:
                cmd.extend(["--resources", "edition/resources"])
            samples = []
            n = args.samples if mode == "home" and design == "formatted" else 1
            first = None
            for _ in range(n):
                dry, ms = cli(exe, args.host, root, *cmd, "--dry-run")
                samples.append([ms, dry["timings"].get("edits")])
                if first is None:
                    first = project(dry)
                assert first == project(dry)
            assert read() == before
            applied, _ = cli(exe, args.host, root, *cmd)
            after = read()
            again, _ = cli(exe, args.host, root, *cmd, "--dry-run")
            assert read() == after
            observation = dict(dry=first, applied=project(applied), repeated=project(again),
                               source=after.decode())
            (out / (case + ".json")).write_text(json.dumps(observation, indent=2, ensure_ascii=False))
            reports.append(dict(id=case, samples=samples))
            print(case, len(dry.get("edits", [])), dry["exitCode"], applied["exitCode"],
                  again["exitCode"], len(again.get("edits", [])), len(after), flush=True)
    assert reports
    (out / "timings.json").write_text(json.dumps(dict(host=args.host, times=reports)))


def compare(args):
    def cases(path):
        return sorted(f.name for f in path.glob("*.json") if f.name != "timings.json")
    paths = cases(args.reference)
    assert paths and paths == cases(args.candidate)
    diffs = collections.Counter()
    for path in paths:
        left, right = [json.loads((d / path).read_bytes()) for d in (args.reference, args.candidate)]
        changes = {}
        for op in left:
            a, b = left[op], right[op]
            if a != b:
                if isinstance(a, dict):
                    changes[op] = sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k))
                else:
                    changes[op] = True
                diffs[op] += 1
        if changes:
            print(json.dumps(dict(case=path, differences=changes)))
    print(json.dumps(dict(cases=len(paths), differences=diffs)))
    return int(bool(diffs))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("generate", "record", "resource_cases"):
        cmd = sub.add_parser(name)
        cmd.add_argument("executable", type=Path)
        cmd.add_argument("host", choices=("wasm", "native", "rust"))
        if name != "generate":
            cmd.add_argument("inputs", type=Path)
            cmd.add_argument("--case", action="append", default=[])
            cmd.add_argument("--samples", type=int, default=1)
        cmd.add_argument("output", type=Path)
    cmd = sub.add_parser("compare")
    cmd.add_argument("reference", type=Path)
    cmd.add_argument("candidate", type=Path)
    args = parser.parse_args()
    raise SystemExit({"generate": generate, "record": record, "resource_cases": resource_cases, "compare": compare}[args.action](args))
