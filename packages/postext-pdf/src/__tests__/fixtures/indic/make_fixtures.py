#!/usr/bin/env python3
"""Rebuild the fonts and the reference shapes of the Indic shaping tests
(#2014, #2023).

Noto Serif Devanagari 2.006, Noto Serif Bengali and Noto Serif Tamil Regular
(SIL OFL 1.1, see OFL.txt), the static files Google Fonts serves (the CLI's
font cache keeps them as `noto-serif-<script>/400-normal.ttf`), each cut
down to the characters of its TEXT with every OpenType layout feature kept
(conjuncts, half forms, reordered and split vowel signs, reph, below-base
forms, mark positioning). Then each test word is shaped by native HarfBuzz
(`hb-shape`), and its glyphs, clusters and advances written to
`hb-shape.json`, which the PDF's own shaping must reproduce.

    python3 make_fixtures.py <cache dir>   # e.g. ~/.cache/postext

Writes `noto-serif-{devanagari,bengali,tamil}-subset.ttf` and `hb-shape.json`.
"""
import json
import os
import subprocess
import sys

from fontTools import subset

HERE = os.path.dirname(os.path.abspath(__file__))
COMMON = ' 0123456789 .,:;-()  ‌‍­'

SCRIPTS = {
    'devanagari': {
        'language': 'hi',
        'dir': ['fonts/noto-serif-devanagari', 'noto-serif-devanagari'],
        'text': ('हिंदी भारत की सबसे अधिक बोली जाने वाली भाषा है। यह देवनागरी लिपि में लिखी जाती है, '
                 'संयुक्ताक्षर मात्राएँ रेफ़ क्षत्रिय विद्यार्थी धर्म कर्म श्रद्धा ज्ञान द्वारा स्त्री राष्ट्र कृष्ण प्रश्न '
                 'किताब पेड़ गाँव अंतरराष्ट्रीय विश्वविद्यालयों प्रतिष्ठित उपन्यासकारों ०१२३४५६७८९'),
        'words': ['क्ष', 'त्र', 'ज्ञ', 'द्ध', 'र्क', 'धर्म', 'कि', 'स्थिति', 'क़िताब', 'राष्ट्र'],
    },
    'bengali': {
        'language': 'bn',
        'dir': ['noto-serif-bengali'],
        'text': ('বাংলা ভাষা বাংলাদেশের রাষ্ট্রভাষা এবং ভারতের পশ্চিমবঙ্গের সরকারি ভাষা। '
                 'কর্ম তর্ক কে কৈ কো কৌ ক্য বাক্য প্রতিষ্ঠান বিশ্ববিদ্যালয় স্বাধীনতা লক্ষ্মী'),
        'words': ['র্ক', 'কর্ম', 'কে', 'কৈ', 'কো', 'কৌ', 'ক্য', 'বাক্য', 'রাষ্ট্রভাষা', 'লক্ষ্মী'],
    },
    'tamil': {
        'language': 'ta',
        'dir': ['noto-serif-tamil'],
        'text': ('தமிழ் உலகின் மிகப் பழமையான மொழிகளில் ஒன்று. இது இந்தியா இலங்கை சிங்கப்பூர் ஆகிய நாடுகளில் '
                 'ஆட்சி மொழியாக உள்ளது. கெ கே கை கொ கோ கௌ க்ஷ ஸ்ரீ பொருள் கோயில் மௌனம்'),
        'words': ['கெ', 'கே', 'கை', 'கொ', 'கோ', 'கௌ', 'க்ஷ', 'ஸ்ரீ', 'பொருள்', 'மௌனம்'],
    },
}


def source(cache, dirs):
    for d in dirs:
        path = os.path.join(cache, d, '400-normal.ttf')
        if os.path.exists(path):
            return path
    sys.exit(f'no 400-normal.ttf under {dirs} in {cache}: run `postext fonts` first')


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    cache = os.path.expanduser(sys.argv[1])
    shapes = {}
    for name, spec in SCRIPTS.items():
        opts = subset.Options()
        opts.layout_features = ['*']
        opts.drop_tables += ['DSIG']
        opts.name_IDs = ['*']
        opts.notdef_outline = True
        font = subset.load_font(source(cache, spec['dir']), opts)
        sub = subset.Subsetter(opts)
        sub.populate(text=spec['text'] + ' ' + ' '.join(spec['words']) + COMMON)
        sub.subset(font)
        out = os.path.join(HERE, f'noto-serif-{name}-subset.ttf')
        subset.save_font(font, out, opts)
        words = {}
        for word in spec['words']:
            raw = subprocess.check_output([
                'hb-shape', out, word, '--direction=ltr', f'--language={spec["language"]}',
                '--output-format=json', '--no-glyph-names',
            ], text=True)
            words[word] = [[g['g'], g['cl'], g['ax'], g['dx'], g['dy']] for g in json.loads(raw)]
        shapes[name] = {'language': spec['language'], 'text': spec['text'], 'words': words}
    with open(os.path.join(HERE, 'hb-shape.json'), 'w', encoding='utf-8') as f:
        json.dump(shapes, f, ensure_ascii=False, indent=1)
        f.write('\n')


if __name__ == '__main__':
    main()
