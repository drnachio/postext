"""Outline the fixed CJK demonstration without changing the book's fonts.

Edit cjk-composition.source.svg and rerun with fontTools (4.63.0 here).
The sample illustrates exact cell positions even when opened offline or
exported by a reader that cannot embed a webfont inside a picture.
"""

from pathlib import Path
import re
from xml.etree import ElementTree

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont


GUIDE = Path(__file__).resolve().parent
FONT = GUIDE.parent / 'apps/web/public/presets/hongloumeng/fonts/NotoSerifSC-Regular.woff2'


def illustration(source):
    face = TTFont(FONT)
    glyphs = face.getGlyphSet()
    cmap = face.getBestCmap()
    paths = {}
    letters = []

    def outlined(match):
        text = ElementTree.fromstring(match.group())
        if 'Noto Serif SC' not in text.get('font-family', ''):
            return match.group()
        letter = text.text
        if not letter or len(letter) != 1 or ord(letter) not in cmap:
            raise ValueError(f'Expected one Chinese character in {match.group()}')
        if letter not in paths:
            pen = SVGPathPen(glyphs)
            glyphs[cmap[ord(letter)]].draw(pen)
            paths[letter] = pen.getCommands()
        letters.append(letter)
        size = float(text.attrib['font-size']) / face['head'].unitsPerEm
        shift = f"translate({text.attrib['x']} {text.attrib['y']}) scale({size:g} -{size:g})"
        return (f'<use href="#grid-{ord(letter):x}" fill="{text.attrib["fill"]}" '
                f'transform="{shift}" aria-label="{letter}"/>')

    svg = re.sub(r'<text\b[^>]*>[^<]*</text>', outlined, source)
    sample = ''.join(letters[:len(letters) // 3])
    if not sample or sample * 3 != ''.join(letters):
        raise ValueError('The horizontal and vertical samples must have the same text')
    opening, body = svg.split('\n', 1)
    definitions = '\n'.join(f'    <path id="grid-{ord(c):x}" d="{d}"/>' for c, d in paths.items())
    return (opening[:-2] + f' · {sample}">\n'
            '  <!-- Fixed sample from Noto Serif SC (SIL Open Font License). -->\n'
            f'  <title>{sample}</title>\n  <defs>\n{definitions}\n  </defs>\n' + body)


if __name__ == '__main__':
    original = (GUIDE / 'cjk-composition.source.svg').read_text(encoding='utf-8')
    (GUIDE / 'resources/cjk-composition.svg').write_text(illustration(original), encoding='utf-8')
