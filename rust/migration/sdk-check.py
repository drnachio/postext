"""Build the same external application against three SDK variants and compare bytes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SAMPLE = ROOT / "docs/examples/open-bundle/lantern.postext"
PROGRAM = Path(__file__).with_name("sdk-client.rs").read_text()
FEATURES = ["publication", "bundled-fonts", "raster", "press-profiles", "course", "pdf-variations"]


def run(base, mode, dependency, target, args):
    src = base / mode
    (src / "src").mkdir(parents=True)
    name = "postext-engine" if mode == "workspace" else "postext"
    item = "postext_engine" if mode == "workspace" else "postext::engine"
    (src / "src/main.rs").write_text(PROGRAM.replace("use api::", f"use {item} as api;\nuse api::", 1))
    manifest = f"""[package]
name = "sdk-{mode}"
version = "0.0.0"
edition = "2024"
rust-version = "1.88"

[dependencies.{name}]
path = {json.dumps(str(dependency))}
default-features = false
features = {json.dumps(FEATURES)}
"""
    if mode == "workspace":
        path = ROOT / "rust/crates/core_maths"
        manifest += f'\n[patch.crates-io.core_maths]\npath = {json.dumps(str(path))}\n'
    (src / "Cargo.toml").write_text(manifest)
    env = dict(os.environ, POSTEXT_SAMPLE=str(SAMPLE), CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0")
    options = ["--offline"] if args.offline else []
    profile = ["--release"] if args.release else []
    subprocess.run(["cargo", "build", *options, *profile, "--quiet"], env=env, cwd=src, check=True)
    path = target / ("release" if args.release else "debug") / ("sdk-" + mode + (".exe" if os.name == "nt" else ""))
    isolated = {k: v for k, v in os.environ.items() if k.upper() in ("SYSTEMROOT", "WINDIR")}
    isolated.update(PATH="", HOME=str(base / "absent"), POSTEXT_BIN=str(base / "missing"),
                    POSTEXT_CACHE_DIR=str(base / "no-cache"), TMPDIR=str(base / "no-temp"))
    data = subprocess.check_output([path], cwd=src, env=isolated)
    print(mode, path.stat().st_size, "executable bytes,", len(data), "checked bytes,", hashlib.sha256(data).hexdigest(),
          flush=True)
    assert not (base / "no-cache").exists() and not (base / "no-temp").exists()
    if args.samples and mode == "registry":
        raw = subprocess.check_output([path, "--time"], cwd=src, env=isolated)
        samples = [[float(v) if i != 1 else int(v) for i, v in enumerate(line.split())] for line in raw.splitlines()]
        assert len(samples) == 101
        args.samples.write_text(json.dumps({"columns": ["ms", "bytes", "openMs", "composeMs", "exportMs"],
                                            "samples": samples}, separators=(",", ":")) + "\n")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--samples", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        base = Path(work)
        target = Path(os.environ.get("CARGO_TARGET_DIR", base / "target")).resolve()
        with tarfile.open(args.archive) as z:
            assert all(member.isfile() for member in z)
            z.extractall(base / "unpacked", filter="data")
        [pkg] = (base / "unpacked").iterdir()
        assert "path = \"../../rust" not in (pkg / "Cargo.toml").read_text()
        assert (pkg / "rust/crates/engine/data/LANGUAGE_NOTICES.txt").is_file()
        for path in ["__tests__/raster/fixtures/src.png", "jats/__fixtures__/article.md",
                     "jats/__fixtures__/resources/sensors.svg"]:
            fixture = Path("packages/postext/src") / path
            assert (pkg / fixture).read_bytes() == (ROOT / fixture).read_bytes(), fixture
        fixtures = Path("packages/postext-pdf/src/__tests__/fixtures/bidi")
        for name in ("IBMPlexSansArabic-Regular.ttf", "OFL.txt"):
            assert (pkg / fixtures / name).read_bytes() == (ROOT / fixtures / name).read_bytes(), name
        reference = run(base, "workspace", ROOT / "rust/crates/engine", target, args)
        for mode, dep in [("checkout", ROOT / "packages/postext-rust"), ("registry", pkg)]:
            data = run(base, mode, dep, target, args)
            if data != reference:
                at = next((i for i, (a, b) in enumerate(zip(data, reference)) if a != b), min(len(data), len(reference)))
                raise ValueError(f"{mode} first difference at {at}: {data[at:at+96]!r} / {reference[at:at+96]!r}")


if __name__ == "__main__":
    main()
