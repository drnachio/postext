#!/usr/bin/env python3
"""Isolated build + strict millimeter layout audit for a single locale of Postext Guide v2.

Usage:
  python3 drafts/postext-guide-v2/build_locale_check.py <locale> [--pdf path/to/out.pdf] [--dpi 95]

Zero shared state: builds strictly inside /tmp/postext-v2-<locale>/ so parallel
subagents can author, build, and balance different locales concurrently without collisions.
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent


def setup_isolated_dir(locale: str) -> Path:
    work = Path(f"/tmp/postext-v2-{locale}")
    bdir = work / "bundle"
    if bdir.exists():
        shutil.rmtree(bdir)
    bdir.mkdir(parents=True, exist_ok=True)
    for name in ("chapters", "resources", "fonts"):
        os.symlink(ROOT / name, bdir / name)
    for cov in ROOT.glob("cover*.md"):
        os.symlink(cov, bdir / cov.name)
    return work


def audit_horizontal(pages_dir: Path, locale: str):
    files = sorted(glob.glob(str(pages_dir / "page-*.png")))
    m_top = 34.0 if locale == "ar" else 32.6
    m_bot = 34.0 if locale == "ar" else 32.6

    uneven = []
    odd_blanks = []
    even_blanks = []
    short_pages = []
    p3_msg = ""

    for i, fp in enumerate(files, 1):
        arr = np.asarray(Image.open(fp).convert("RGB"))
        H, W, _ = arr.shape
        mm_per_px = 280.0 / H
        ink = arr.min(axis=2) < 245
        tot = 100.0 * ink.mean()
        side = "ODD (R)" if i % 2 else "EVEN(L)"

        if tot < 0.5:
            (odd_blanks if i % 2 else even_blanks).append(i)
            continue
        if tot > 82 or i in (1, 2, len(files)):
            continue

        lx0, lx1 = int(W * (20.5 / 210.0)), int(W * (98.0 / 210.0))
        rx0, rx1 = int(W * (112.0 / 210.0)), int(W * (189.5 / 210.0))

        # Special Page 3 prose check above QR footnotes
        if i == 3:
            py0, py1 = int(H * (60 / 280.0)), int(H * (232 / 280.0))
            ly = np.where(ink[py0:py1, lx0:lx1].any(axis=1))[0]
            ry = np.where(ink[py0:py1, rx0:rx1].any(axis=1))[0]
            if len(ly) and len(ry):
                l_mm = (py0 + ly[-1]) * mm_per_px
                r_mm = (py0 + ry[-1]) * mm_per_px
                pdiff = abs(l_mm - r_mm)
                p3_msg = f"p.003 PROSE: L={l_mm:.1f}mm R={r_mm:.1f}mm diff={pdiff:.1f}mm"
                if pdiff > 2.8:
                    uneven.append((3, pdiff, l_mm, r_mm))
                    print(f"p.003 [ODD (R)] UNEVEN_PROSE({pdiff:.1f}mm: L={l_mm:.1f} R={r_mm:.1f})")
            continue

        y0 = int(H * ((m_top - 0.6) / 280.0))
        y1 = int(H * (1.0 - (m_bot - 0.6) / 280.0))

        l_rows = ink[y0:y1, lx0:lx1].any(axis=1)
        r_rows = ink[y0:y1, rx0:rx1].any(axis=1)
        lys = np.where(l_rows)[0]
        rys = np.where(r_rows)[0]
        l_sh = ((len(l_rows) - 1) - lys[-1]) * mm_per_px if len(lys) else (y1 - y0) * mm_per_px
        r_sh = ((len(r_rows) - 1) - rys[-1]) * mm_per_px if len(rys) else (y1 - y0) * mm_per_px

        diff = abs(l_sh - r_sh)
        flags = []
        if diff > 2.8:
            uneven.append((i, diff, l_sh, r_sh))
            flags.append(f"UNEVEN({diff:.1f}mm: L_sh={l_sh:.1f} R_sh={r_sh:.1f})")
        if max(l_sh, r_sh) > 24.0:
            short_pages.append((i, l_sh, r_sh))
            flags.append(f"SHORT(L={l_sh:.0f}mm,R={r_sh:.0f}mm)")
        if flags:
            print(f"p.{i:03d} [{side}] " + " | ".join(flags))

    print(f"\n=== [{locale}] STRICT SUMMARY ({len(files)} pages) ===")
    if p3_msg:
        print(p3_msg)
    print(f"EVEN blanks: {len(even_blanks)} | ODD blanks: {len(odd_blanks)} {odd_blanks}")
    print(f"UNEVEN (>2.8mm diff): {len(uneven)} pages")
    print(f"SHORT (>24mm from foot): {len(short_pages)} pages")
    return len(files), len(odd_blanks), len(uneven), len(short_pages)


def audit_vertical(pages_dir: Path, locale: str):
    """Vertical-rl (zh-Hans, ja): two stacked tiers flowing right-to-left."""
    files = sorted(glob.glob(str(pages_dir / "page-*.png")))
    uneven = []
    odd_blanks = []
    even_blanks = []
    short_pages = []

    for i, fp in enumerate(files, 1):
        arr = np.asarray(Image.open(fp).convert("RGB"))
        H, W, _ = arr.shape
        mm_per_px = 210.0 / W
        ink = arr.min(axis=2) < 245
        tot = 100.0 * ink.mean()
        side = "ODD (L)" if i % 2 else "EVEN(R)"

        if tot < 0.5:
            (odd_blanks if i % 2 else even_blanks).append(i)
            continue
        if tot > 82 or i in (1, 2, len(files)):
            continue

        # Top tier (y=24..132mm) vs Bottom tier (y=148..256mm), flowing right-to-left (x=20..190mm)
        x0, x1 = int(W * (19.5 / 210.0)), int(W * (190.5 / 210.0))
        ty0, ty1 = int(H * (24.0 / 280.0)), int(H * (132.0 / 280.0))
        by0, by1 = int(H * (148.0 / 280.0)), int(H * (256.0 / 280.0))

        t_cols = ink[ty0:ty1, x0:x1].any(axis=0)
        b_cols = ink[by0:by1, x0:x1].any(axis=0)
        txs = np.where(t_cols)[0]
        bxs = np.where(b_cols)[0]
        # Leftmost ink marks the END of a vertical-rl tier (distance from left margin x0)
        t_sh = txs[0] * mm_per_px if len(txs) else (x1 - x0) * mm_per_px
        b_sh = bxs[0] * mm_per_px if len(bxs) else (x1 - x0) * mm_per_px

        diff = abs(t_sh - b_sh)
        flags = []
        if diff > 4.0:
            uneven.append((i, diff, t_sh, b_sh))
            flags.append(f"UNEVEN_TIERS({diff:.1f}mm: Top_sh={t_sh:.1f} Bot_sh={b_sh:.1f})")
        if max(t_sh, b_sh) > 28.0:
            short_pages.append((i, t_sh, b_sh))
            flags.append(f"SHORT(Top={t_sh:.0f}mm,Bot={b_sh:.0f}mm)")
        if flags:
            print(f"p.{i:03d} [{side}] " + " | ".join(flags))

    print(f"\n=== [{locale}] VERTICAL STRICT SUMMARY ({len(files)} pages) ===")
    print(f"EVEN blanks: {len(even_blanks)} | ODD blanks: {len(odd_blanks)} {odd_blanks}")
    print(f"UNEVEN TIERS (>4.0mm diff): {len(uneven)} pages")
    print(f"SHORT (>28mm from left): {len(short_pages)} pages")
    return len(files), len(odd_blanks), len(uneven), len(short_pages)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("locale")
    ap.add_argument("--dpi", type=int, default=95)
    ap.add_argument("--pdf", default=None)
    ap.add_argument("--skip-svg", action="store_true")
    args = ap.parse_args()
    loc = args.locale

    if not args.skip_svg:
        subprocess.run([sys.executable, str(ROOT / "build_illustrations.py"), "--locale", loc], check=True)

    work = setup_isolated_dir(loc)
    bdir = work / "bundle"
    pages_dir = work / "pages"
    if pages_dir.exists():
        shutil.rmtree(pages_dir)

    subprocess.run(
        [sys.executable, str(ROOT / "build_preset.py"), "--standalone", loc, "--out", str(bdir / "preset.json")],
        check=True,
    )

    # Check warnings
    chk = subprocess.run(["postext", "check", str(bdir), "--json", "--offline"], capture_output=True, text=True)
    if chk.stdout.strip():
        try:
            data = json.loads(chk.stdout)
            warns = data.get("warnings", [])
            print(f"[{loc}] postext check: {data.get('pages')} pages, {len(warns)} warnings")
            for w in warns[:15]:
                print(f"  WARN {w.get('kind')}: {w.get('message')} ({w.get('at')}, p.{w.get('page')})")
        except json.JSONDecodeError:
            print(chk.stdout[:500])

    # Build images (+ optional PDF)
    cmd = ["postext", "build", str(bdir), "--images", str(pages_dir), "--dpi", str(args.dpi), "--offline"]
    if args.pdf:
        Path(args.pdf).parent.mkdir(parents=True, exist_ok=True)
        cmd += ["--pdf", args.pdf]
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout)
        print(res.stderr)
        sys.exit(res.returncode)

    if loc in ("zh-Hans", "ja"):
        audit_vertical(pages_dir, loc)
    else:
        audit_horizontal(pages_dir, loc)


if __name__ == "__main__":
    main()
