#!/usr/bin/env python3
"""Check that the fonts command populates the cache of offline builds (#2757).

Run with --cli PATH for a fresh download into a temporary cache, or
--image NAME to test the fonts target of the release Dockerfile without
network access. In image mode pass --family for a custom FONTS build.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile


def run(cmd, directory, source=None):
    task = subprocess.run(cmd, input=source, cwd=directory, capture_output=True, timeout=120)
    if task.returncode:
        raise SystemExit(f"{cmd} exited {task.returncode}: {task.stderr[:400]!r}")
    return task.stdout


def verify(cmd, directory, family, cache):
    for kind in ("check", "pdf", "html"):
        out = [] if kind == "check" else ["-o", f"/tmp/test.{kind}" if not cache else f"test.{kind}"]
        result = json.loads(run([*cmd, kind, "-", "--offline", "--json", *cache,
                                 "--set", f"bodyText.fontFamily={family}", *out],
                                directory, b"Some text.\n"))
        if (result["engine"] != "native" or result["exitCode"] != 0 or result["pages"] != 1
                or result["fonts"]["fallbacks"] or result["warnings"]):
            raise SystemExit(f"{family}, {kind}: {result.get('fonts')} {result.get('warnings')}")
    print(f"{family}: check, PDF and HTML offline without fallback")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--cli", type=Path)
    source.add_argument("--image")
    parser.add_argument("--family", action="append")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        if args.cli:
            if args.family:
                parser.error("--family applies to --image only")
            cmd = [args.cli.resolve(strict=True)]
            cache = ["--cache-dir", "cache"]
            # The negative control must actually depend on the missing face.
            result = json.loads(run([*cmd, "check", "-", "--offline", "--json", *cache,
                                     "--set", "bodyText.fontFamily=Alegreya"], work, b"Some text.\n"))
            if not any(w["kind"] == "missingFont" for w in result["warnings"]):
                raise SystemExit("Empty cache did not reproduce a missing font")
            run([*cmd, "fonts", "Alegreya", "--weights", "400,700", *cache], work)
            for weight in (400, 700):
                path = Path(work) / f"cache/fonts/alegreya/{weight}-normal.ttf"
                if path.stat().st_size == 0:
                    raise SystemExit(f"Empty {path}")
            verify(cmd, work, "Alegreya", cache)
        else:
            families = args.family
            if not families:
                dockerfile = Path(__file__).resolve().parents[2] / "packages/postext-cli/docker/Dockerfile"
                defaults = re.search(r'^ARG FONTS="([^"]+)"$', dockerfile.read_text(encoding="utf-8"), re.M)
                if not defaults:
                    raise SystemExit("Cannot find the default font list")
                families = defaults[1].split(";")
            # No mount from the checkout or another container. Each invocation
            # sees only the families in the published image.
            cmd = ["docker", "run", "--rm", "--pull=never", "-i", "--network", "none", args.image]
            for family in families:
                verify(cmd, work, family, [])


if __name__ == "__main__":
    main()
