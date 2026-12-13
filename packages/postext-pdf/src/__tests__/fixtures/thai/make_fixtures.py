#!/usr/bin/env python3
"""Rebuild the font of the Thai shaping tests (#2015).

Noto Serif Thai Regular (SIL OFL 1.1, see OFL.txt), the static file Google
Fonts serves (the CLI's font cache keeps it as
`noto-serif-thai/400-normal.ttf`), cut down to the characters of TEXT with
every OpenType layout feature kept (tone marks lifted over a vowel above,
the sara am decomposed, marks positioned).

    python3 make_fixtures.py <NotoSerifThai-Regular.ttf>

Writes `noto-serif-thai-subset.ttf`.
"""
import os
import sys

from fontTools import subset

HERE = os.path.dirname(os.path.abspath(__file__))
TEXT = ('มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ ต่างมีเหตุผลและมโนธรรม '
        'และควรปฏิบัติต่อกันด้วยเจตนารมณ์แห่งภราดรภาพ ทุกๆ คน น้ำ ที่ ปี่ ๆ ฯ '
        '0123456789 ๐๑๒๓๔๕๖๗๘๙ .,:;-()  ‌‍')


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    opts = subset.Options()
    opts.layout_features = ['*']
    opts.drop_tables += ['DSIG']
    opts.name_IDs = ['*']
    opts.notdef_outline = True
    font = subset.load_font(sys.argv[1], opts)
    sub = subset.Subsetter(opts)
    sub.populate(text=TEXT)
    sub.subset(font)
    subset.save_font(font, os.path.join(HERE, 'noto-serif-thai-subset.ttf'), opts)


if __name__ == '__main__':
    main()
