"""Replay equivalent missing and declared media through archive and folder commands."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time
import zipfile

from anchor_checks import check

HERE = Path(__file__).parent
IMAGE = Path("packages/postext-idml/corpus/pictures/lamp.png")
MOVIE = Path("cookbook/pendulum-lab-video-players/assets/pendulum-small.mp4")
DRAWING = b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="46"><rect width="61" height="40"/></svg>'
SHOWN = 'Alba.\n\n::resource{id="ship"}\n\nSur.'
UNUSED = 'Alba.\n\nSur.'


def cases():
    """Only the project declaration changes. A different file never satisfies a missing identity."""
    for kind, file in (("bitmap", "ship.png"), ("svg", "ship.svg")):
        spec = dict(kind=kind, file=file)
        for key, names in [("present", [file]), ("missing", []), ("renamed", ["old-" + file])]:
            yield f"{kind}-{key}", spec, names, SHOWN
        yield f"{kind}-unused", spec, [], UNUSED
        yield f"{kind}-folder", dict(spec, file="art/" + file), ["art/" + file], SHOWN
        yield f"{kind}-relative", dict(spec, file="./" + file), [file], SHOWN
    clip = dict(kind="video", file="ship.mp4", poster="ship.png",
                video=dict(source="file", url="https://example.org/ship.mp4"))
    for key, names in [
        ("present", ["ship.mp4", "ship.png"]), ("missing", []),
        ("no-poster", ["ship.mp4"]), ("no-movie", ["ship.png"]),
        ("replaced-poster", ["ship.mp4", "old-ship.png"]),
        ("replaced-movie", ["old-ship.mp4", "ship.png"]),
    ]:
        yield "clip-" + key, clip, names, SHOWN
    yield "clip-unused", clip, [], UNUSED
    yield "clip-non-image", dict(clip, poster="ship.mp4"), ["ship.mp4"], SHOWN
    yield "clip-no-declaration", dict(kind="video", video=clip["video"]), [], SHOWN
    yield "clip-online", dict(kind="video", poster="ship.png", video=dict(source="vimeo", url="vimeo.com/12")), [], SHOWN
    yield "clip-online-present", dict(kind="video", poster="ship.png",
                                      video=dict(source="vimeo", url="vimeo.com/12")), ["ship.png"], SHOWN
    editor = dict(clip["video"], fileId="old.mp4",
                  poster=dict(fileId="old.png", format="png", width=64, height=240))
    yield "clip-editor", dict(kind="video", video=editor), [], SHOWN
    yield "clip-editor-files", dict(kind="video", video=editor), ["old.png", "old.mp4"], SHOWN
    yield "clip-authoritative", dict(clip, video=editor), ["ship.png", "ship.mp4"], SHOWN
    yield "clip-no-fallback", dict(clip, video=editor), ["old.png", "old.mp4"], SHOWN
    yield "clip-inferred", dict(file="ship.mp4", poster="ship.png"), ["ship.mp4", "ship.png"], SHOWN
    yield "clip-inferred-absent", dict(file="ship.mp4", poster="ship.png"), [], SHOWN


def files(config, fields, names, text):
    item = dict(id="ship", typeId="figure", caption="Costa.", altText="Velero",
                placement=dict(position="here"), width=64, height=46, **fields)
    spec = dict(name="Puerto", id="puerto", version=1, configVersion=29, locale="es",
                config=config, markdown="one.md", resources=[item])
    result = {"preset.json": json.dumps(spec, ensure_ascii=False).encode(), "one.md": text.encode()}
    for name in names:
        result[name] = MOVIE.read_bytes() if name.endswith(".mp4") else (
            DRAWING if name.endswith(".svg") else IMAGE.read_bytes())
    return result


def collect(args, base):
    fonts = base / "fonts"
    fonts.mkdir()
    shutil.copy("apps/web/public/fonts/Lora-Regular.ttf", fonts)
    env = dict(os.environ, POSTEXT_CACHE_DIR=str(base / "cache"), POSTEXT_THREADS="1")
    if args.engine == "rust":
        cmd = [str(args.binary.resolve())]
        env["PATH"] = ""
    else:
        cmd = ["packages/postext-cli/node_modules/.bin/bun", "packages/postext-cli/src/main.ts"]
        env["POSTEXT_ENGINE"] = args.engine
    config = json.loads((HERE / "reflow.json").read_text())["config"]
    config["page"]["height"]["value"] = 224
    for name, spec, names, body in cases():
        data = files(config, spec, names, body)
        archive, folder = base / (name + ".postext"), base / name
        with zipfile.ZipFile(archive, "w") as z:
            for file, payload in data.items():
                z.writestr(zipfile.ZipInfo(file), payload)
                path = folder / file
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(payload)
        for kind, path in (("bundle", archive), ("folder", folder)):
            start = time.perf_counter_ns()
            p = subprocess.run(cmd + ["check", str(path), "--offline", "--json", "--font-dir", str(fonts)],
                               env=env, capture_output=True, timeout=60, check=False)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            check(p.returncode in (0, 1), (name, p.returncode, p.stderr[:300]))
            info = json.loads(p.stdout)
            check(info["ok"] == (p.returncode == 0), (name, info))
            text = info.get("error")
            if text:
                text = text.replace(str(path), "<book>")
            yield dict(key=name + "-" + kind, status=p.returncode, pages=info.get("pages"), error=text,
                       warnings=info["warnings"], ms=elapsed)


def run(args):
    with tempfile.TemporaryDirectory() as d:
        rows = list(collect(args, Path(d)))
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(rows, file, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
        file.write("\n")
    print(args.engine, len(rows), Counter(r["status"] for r in rows), statistics.median(r["ms"] for r in rows))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("engine", choices=["wasm", "native", "rust"])
    p.add_argument("output", type=Path)
    p.add_argument("--binary", type=Path)
    args = p.parse_args()
    if args.engine == "rust" and not args.binary:
        p.error("the Rust run requires --binary")
    run(args)
