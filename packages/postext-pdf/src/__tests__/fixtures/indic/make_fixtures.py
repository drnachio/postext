#!/usr/bin/env python3
"""Rebuild the font of the Indic shaping tests (#2014).

Noto Serif Devanagari 2.006 Regular (SIL OFL 1.1, see OFL.txt), the static
file Google Fonts serves (the CLI's font cache keeps it as
`noto-serif-devanagari/400-normal.ttf`), cut down to the characters of
TEXT with every OpenType layout feature kept (conjuncts, half forms, the
reordered i-matra, reph, below-base forms, mark positioning).

    python3 make_fixtures.py <NotoSerifDevanagari-Regular.ttf>

Writes `noto-serif-devanagari-subset.ttf`.
"""
import os
import sys

from fontTools import subset

HERE = os.path.dirname(os.path.abspath(__file__))
TEXT = ('हिंदी भारत की सबसे अधिक बोली जाने वाली भाषा है। यह देवनागरी लिपि में लिखी जाती है, '
        'संयुक्ताक्षर मात्राएँ रेफ़ क्षत्रिय विद्यार्थी धर्म कर्म श्रद्धा ज्ञान द्वारा स्त्री राष्ट्र कृष्ण प्रश्न '
        'किताब पेड़ गाँव अंतरराष्ट्रीय विश्वविद्यालयों प्रतिष्ठित उपन्यासकारों '
        '0123456789 ०१२३४५६७८९ .,:;-()  ‌‍­')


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
    subset.save_font(font, os.path.join(HERE, 'noto-serif-devanagari-subset.ttf'), opts)


if __name__ == '__main__':
    main()
