"""Replay a selection of the review corpus through an actual command client."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import zipfile

from anchor_checks import read


KEYS = (
    "1-content-middle", "1-upright-inline", "1-upright-ignored", "2-upright-ignored",
    "review-1-heading", "review-2-heading", "review-video-wrong", "review-video-local",
    "review-source-embed", "review-source-both", "review-source-unused", "review-vertical-embed",
    "review-vertical-both", "review-vertical-unicode", "review-vertical-again",
)
STILLS = (
    "natural-column-low", "fit-column-low", "natural-column-lamp", "fit-column-lamp",
    "natural-here-lamp", "fit-here-lamp", "natural-here-crop", "fit-first-safezoom",
    "natural-first-file", "natural-first-policy", "natural-first-header", "natural-first-conflict",
    "fit-here-body", "fit-here-band", "natural-first-inside", "natural-break-lamp",
    "fit-half-oversize", "fit-fixed-oversize", "natural-span-ppi", "fit-span-lamp",
)
KINDS = {"emptyCaption", "videoWithoutPoster", "videoWithoutUrl", "videoUrlInvalid",
         "rotateIgnoredVertical", "resourceMoved"}


def declaration(resource):
    """Express an editor resource as a preset.json BundleResourceSpec."""
    entry = {k: v for k, v in resource.items() if k not in ("createdAt", "updatedAt", "bitmap", "svg")}
    if "bitmap" in resource or "svg" in resource:
        b = resource[resource["kind"]]
        entry.update(file=b["fileId"], width=b["width"], height=b["height"])
        for name in ("resolution", "fileResolution"):
            if name in b:
                entry[name] = b[name]
    if "video" in resource:
        v = resource["video"]
        entry["video"] = {k: value for k, value in v.items() if k not in ("fileId", "poster")}
        if v.get("fileId") and v.get("source", "file") == "file":
            entry["file"] = v["fileId"]
        if "poster" in v:
            b = v["poster"]
            entry.update(poster=b["fileId"], width=b["width"], height=b["height"])
    return entry


def run(a, base):
    inputs = read(a.inputs)
    kinds = {"unknownDirective", "malformedEmbed"} if a.literal else KINDS
    fonts = base / "fonts"
    fonts.mkdir()
    shutil.copy("apps/web/public/fonts/Lora-Regular.ttf", fonts)
    env = dict(os.environ, POSTEXT_CACHE_DIR=str(base / "cache"), POSTEXT_THREADS="1")
    if a.engine == "rust":
        cmd = [str(a.binary.resolve())]
        env["PATH"] = ""
    else:
        cmd = ["packages/postext-cli/node_modules/.bin/bun", "packages/postext-cli/src/main.ts"]
        env["POSTEXT_ENGINE"] = a.engine
    keys = inputs if a.literal else KEYS
    if a.stills:
        keys = ["still-" + name for name in STILLS]
        kinds = KINDS | {"pictureBelowPrintSize"}
    for key in keys:
        r = inputs[key]
        manifest = dict(name="Puerto", id="puerto", version=1, configVersion=29, locale="es",
                        config=r["config"], markdown="one.md", resources=r["resources"])
        if not a.editor_shape:
            manifest["resources"] = [declaration(v) for v in manifest["resources"]]
        bundle = base / (key + ".postext")
        for rev, value in enumerate(("markdown", "changed")):
            with zipfile.ZipFile(bundle, "w") as archive:
                archive.writestr("preset.json", json.dumps(manifest, ensure_ascii=False))
                archive.writestr("one.md", r[value])
                if not a.editor_shape:
                    # Each declaration supplies its own print dimensions.
                    for obj in manifest["resources"]:
                        for name in ("file", "poster"):
                            if name not in obj:
                                continue
                            if obj[name].endswith(".svg"):
                                archive.writestr(obj[name], '<svg xmlns="http://www.w3.org/2000/svg" '
                                                 'width="100" height="14"><path d="M1 1L4 8H8Z"/></svg>')
                                continue
                            data = ("cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4"
                                    if obj[name].endswith(".mp4") else "packages/postext-idml/corpus/pictures/lamp.png")
                            archive.write(data, obj[name])
            t = time.perf_counter_ns()
            p = subprocess.run(cmd + ["check", str(bundle), "--json", "--offline", "--font-dir", str(fonts)],
                               env=env, capture_output=True, timeout=60, check=False)
            elapsed = (time.perf_counter_ns() - t) / 1e6
            if p.returncode:
                raise RuntimeError((key, p.returncode, p.stderr[:300], p.stdout[:360]))
            report = json.loads(p.stdout)
            if not report["ok"] or not report.get("pages"):
                raise ValueError((key, report))
            yield dict(key=key, revision=rev, pages=report["pages"],
                       warnings=[w for w in report["warnings"] if w["kind"] in kinds],
                       others=[w["kind"] for w in report["warnings"] if w["kind"] not in kinds],
                       ms=elapsed)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("engine", choices=["wasm", "native", "rust"])
    p.add_argument("inputs", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--binary", type=Path)
    p.add_argument("--stills", action="store_true", help="check the ordinary picture suite")
    p.add_argument("--literal", action="store_true", help="check the literal directive suite")
    p.add_argument("--editor-shape", action="store_true", help="probe raw editor entries inside an archive")
    args = p.parse_args()
    if args.engine == "rust" and not args.binary:
        p.error("the Rust run requires --binary")
    with tempfile.TemporaryDirectory() as d:
        rows = list(run(args, Path(d)))
    with args.output.open("x") as f:
        print(json.dumps(rows, ensure_ascii=False, separators=(",", ":")), file=f)
    print(args.engine, len(rows), sum(len(r["warnings"]) for r in rows))
