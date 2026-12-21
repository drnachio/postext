#!/usr/bin/env python3
"""Subset the Noto Sans KR Bold static face used by #2568 with fontTools.

(c) 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name
'Source'. SIL Open Font License 1.1, see OFL.txt.

    python3 make_running_fixture.py ~/.cache/postext/fonts/noto-sans-kr/700-normal.ttf

Preserve both contextual and language-specific space features and the
Latin kerning and ligature control. CI tests read the small TTF directly.
"""
from hashlib import sha256
from pathlib import Path
import sys

from fontTools import subset


def build(path):
    if sha256(path.read_bytes()).hexdigest() != "7c81aeacbc15d1a18de6928dddf66cf272fa1dcc401715cfd8325def9390533f":
        raise ValueError("use the static Noto Sans KR Bold input of spaces-before.json")
    options = subset.Options()
    options.layout_features = ["locl", "calt", "ccmp", "liga", "kern"]
    options.drop_tables += ["DSIG", "STAT", "vhea", "vmtx", "VORG", "BASE"]
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    options.notdef_outline = True
    options.hinting = False
    options.recalc_timestamp = False
    font = subset.load_font(str(path), options)
    sub = subset.Subsetter(options)
    sub.populate(text="첫 번째 장 두 세 네 다섯 제 12 한지. AV To office B\u00a0")
    sub.subset(font)
    font.flavor = None
    subset.save_font(font, str(Path(__file__).with_name("noto-sans-kr-running.ttf")), options)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    build(Path(sys.argv[1]))
