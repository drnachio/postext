#!/usr/bin/env python3
"""Small documents made at random, as cases for `tree/reference.mjs`.

    documents.py KIND COUNT SEED OUT.jsonl
    documents.py --kinds

One case stands in each line: {"key", "markdown", "config", "resources"}. The
case `KIND SEED/N` depends only on its key, so a count can grow and one case
can be made again by itself. README.md names the decision behind each kind.
"""
import json, random, sys

from medley import medley

RIVER = ('the river rises in the hills and runs for many miles through a dry valley before it meets the sea at a wide '
         'mouth where boats wait for the evening tide').split()
ARABIC = ('الكتاب في صفحة النص والحروف من كل فصل يبدأ السطر حتى نهاية العمود قال المؤلف إن القارئ يحتاج إلى خط واضح '
          'وهوامش كافية لأن العين تتعب بسرعة مع الأسطر الطويلة مدرسة مستشفى طباعة ورق حبر كلمة جملة كَتَبَ مُحَمَّدٌ الدَّرْسَ').split()
JAPANESE = '春の庭では蜂が早くから飛び回り、庭師は正午まで一匹ずつ数えて小さな帳面に書きとめる。'
KANA = ('クリックす。私は見た。これ、それ、あれ。「す。」と言う・・・そして……さよなら——ト。ヨ、ノン、フル。タ・ト。ア、イ。ッ、ャ。々、〇。'
        '（す）『れ、』ー。〜、！？す！れ？り」り。く、レ、ワ、ト、ド。')
HAN = '他说：“你好。”然后，走了……这是《书名》，很好——是的。‘一’、“二”；三！四？（五）【六】·七，八。了，“”’”'
SIDES = ('top', 'bottom', 'left', 'right')


def px(v):
    return {'value': v, 'unit': 'px'}


def pt(v):
    return {'value': v, 'unit': 'pt'}


def mm(v):
    return {'value': v, 'unit': 'mm'}


def ink(v):
    return {'hex': v, 'model': 'hex'}


class Case:
    """The choices and the pieces of one document."""

    def __init__(self, key, script='latin'):
        # Only random() gives the same numbers in every version of Python.
        self.draw = random.Random(key).random
        self.script = script
        self.resources = []
        self.notes = 0

    def chance(self, part):
        return self.draw() < part

    def int(self, low, high):
        return low + int(self.draw() * (high - low + 1))

    def pick(self, *choices):
        return choices[int(self.draw() * len(choices))]

    def words(self, low, high):
        """Some words without a stop."""
        count = self.int(low, high)
        if self.script == 'japanese':
            return (JAPANESE * (count // 20 + 1))[:2 * count]
        start, text = self.int(0, len(RIVER) - 1), ARABIC if self.script == 'arabic' else RIVER
        text = ' '.join(text[(start + i) % len(text)] for i in range(count))
        return text[0].upper() + text[1:]

    def par(self, low=5, high=90):
        return self.words(low, high) + ('。' if self.script == 'japanese' else '.')

    def head(self, *levels):
        return '#' * self.pick(*levels or (1, 2, 2, 3)) + ' ' + self.words(1, 6)

    def items(self, low=2, high=5, longest=34, mark='- '):
        return '\n'.join(mark + self.par(4, longest) for _ in range(self.int(low, high)))

    def box(self, attrs='', kind='note', low=5, high=50, title=True):
        name = f' title="{self.words(1, 3)}"' if title else ''
        return f':::callout{{type="{kind}"{name}{attrs}}}\n{self.par(low, high)}\n:::'

    def part(self, text=''):
        return f':::part{{number={self.pick("I", "II")} title="{self.words(1, 4)}"}}\n{text}{chr(10) if text else ""}:::'

    def listing(self, low, high, attrs=''):
        long = self.draw()
        row = lambda i: f'let v{i} = ' + self.words(*((8, 22) if self.chance(long) else (1, 3))).lower() + ';'
        return f'```js{attrs}\n' + '\n'.join(row(i) for i in range(self.int(low, high))) + '\n```'

    def note(self, low=5, high=60):
        self.notes += 1
        return f'{self.words(5, 80)}[^n{self.notes}].\n\n[^n{self.notes}]: {self.par(low, high)}'

    def figure(self, placement=None, height=None, caption=None, width=700):
        name = f'f{len(self.resources)}'
        height = height or self.pick(100, 200, 300, 500)
        svg = (f"<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' viewBox='0 0 {width} {height}'>"
               f"<rect width='{width}' height='{height}' fill='#446688'/></svg>")
        self.resources.append({'id': name, 'typeId': 'figure', 'kind': 'svg', 'svg': {'source': svg, 'width': width, 'height': height},
                               **({'caption': caption} if caption else {}), 'placement': placement or {}})
        return name

    def table(self, rows, placement=None, **more):
        name = f't{len(self.resources)}'
        cell = lambda: {'content': self.words(1, 6)}
        model = {'rows': [[cell() for _ in range(3)] for _ in range(rows)], **more}
        self.resources.append({'id': name, 'typeId': 'table', 'kind': 'table', 'table': {'model': model}, 'placement': placement or {}})
        return name

    def put(self, name):
        return f'::resource{{id="{name}"}}'

    def cite(self, name):
        return f'As :ref{{id="{name}"}} shows. {self.par()}'

    def sheet(self, width=120, height=110, layout='double', vertical=False, **more):
        """The settings of a small sheet, in the faces of the command-line package."""
        config = {'page': {'sizePreset': 'custom', 'width': mm(width), 'height': mm(height), 'dpi': 150}, 'layout': {'layoutType': layout},
                  'bodyText': {'fontFamily': 'EB Garamond', 'fontSize': pt(10), 'lineHeight': pt(13)},
                  'headings': {'fontFamily': 'EB Garamond'}, 'locale': 'en',
                  'codeStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400, 'titleStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400}}}
        if vertical:
            config['layout']['writingMode'] = 'vertical-rl'
            config['page']['binding'] = 'right'
        return {**config, **more}

    def sized(self, vertical=False, **more):
        return self.sheet(self.pick(110, 120, 140, 160), self.pick(80, 110, 140), self.pick('single', 'double', 'double'), vertical, **more)


def join(blocks):
    return '\n\n'.join(blocks) + '\n'


# Decision 452: pages with closing bands, parts, hidden titles and vertical text.

def before_part(c):
    body = [c.par()] + [c.pick(c.par, c.head)() for _ in range(c.int(0, 3))] + [c.head() for _ in range(c.int(1, 2))]
    body += [c.part()] + [c.pick(c.par, c.par, c.head)() for _ in range(c.int(1, 4))]
    return body, c.sheet(layout=c.pick('single', 'double'), **({'parts': {'page': False}} if c.chance(.5) else {}))


def formulas(c):
    formula = lambda: '$$\n' + c.pick(r'\int_0^1 f(x)\,dx', r'\frac{a}{b} = c', r'x^2 + y^2 = z^2') + '\n$$'
    body = [c.pick(c.par, c.par, c.head, formula, formula, c.items)() for _ in range(c.int(1, 7))] + [formula()]
    return body + ([c.par()] if c.chance(.4) else []), c.sheet(layout=c.pick('single', 'double', 'double'))


def closing_tables(c):
    body = []
    for _ in range(c.int(1, 3)):
        body += [c.par(), c.cite(c.table(c.int(2, 14), {'position': c.pick('auto', 'top', 'bottom', 'here')}))]
        if c.chance(.4):
            body += [c.head(1, 2), c.par()]
    return body, c.sheet()


def wide_titles(c):
    body = [c.pick(c.par, c.par, c.head, c.items, c.box)() for _ in range(c.int(3, 9))]
    levels = [{'level': c.pick(1, 2), 'span': 'page', **({'hidden': True} if c.chance(.4) else {})}]
    return body, c.sheet(headings={'fontFamily': 'EB Garamond', 'levels': levels})


def parts(c):
    breaks = {b: {'enabled': c.chance(.8), 'parity': c.pick('any', 'odd', 'even', 'always-odd', 'always-even')}
              for b in ('breakBefore', 'breakAfter') if c.chance(.5)}
    if c.chance(.2):
        breaks['page'] = False
    figure = lambda: c.cite(c.figure({'position': c.pick('top', 'bottom', 'here')}))
    rule = lambda: c.pick(':::pagebreak', ':::columnbreak', ':::space{lines=2}')
    body = [c.pick(c.par, c.par, c.par, c.head, c.box, c.note, c.items, figure, rule)() for _ in range(c.int(2, 6))]
    for _ in range(c.pick(1, 1, 2)):
        body.insert(c.int(1, len(body)), c.part('' if c.chance(.6) else c.par(3, 60)))
    return body, c.sized(**({'parts': breaks} if breaks else {}))


def part_text(c):
    piece = lambda: c.pick(lambda: c.par(20, 260), lambda: c.par(20, 260), c.items, c.head, c.note, lambda: '> ' + c.par(), c.box)()
    body = ([c.par(20, 200)] if c.chance(.6) else []) + [c.part(join(piece() for _ in range(c.int(1, 3))).rstrip())]
    body += [piece() for _ in range(c.int(1, 3))] if c.chance(.8) else []
    breaks = {b: {'enabled': False} for b, p in (('breakAfter', .5), ('breakBefore', .3)) if c.chance(p)}
    return body, c.sheet(110, 90, c.pick('single', 'double', 'oneAndHalf'), c.chance(.25), parts=breaks)


def chapter_notes(c):
    body = [c.pick(c.par, c.note, c.note, c.head, c.items)() for _ in range(c.int(2, 7))] + [c.note()]
    return body, c.sheet(layout=c.pick('single', 'double', 'double', 'oneAndHalf'), footnotes={'placement': 'chapterEnd'})


# Decision 478: figures and tables that notes at the end of a chapter name.

def note_figures(c):
    place = lambda: {k: v for k, v, p in (('position', c.pick('auto', 'top', 'bottom', 'here', 'paragraph'), .6), ('span', 'page', .15)) if c.chance(p)}
    objects = [c.figure(place(), caption=c.words(2, 9)) if c.chance(.7) else c.table(c.int(2, 7), place()) for _ in range(c.int(1, 5))]
    name = lambda: f':ref{{id="{c.pick(*objects)}"}}'

    def note():
        c.notes += 1
        text = ' '.join(c.pick(lambda: c.words(1, 20), name, name)() for _ in range(c.int(1, 4)))
        definition = f'[^n{c.notes}]: See {text}.'
        call = f'{c.words(5, 80)}[^n{c.notes}] {c.words(1, 9)}.'
        return f'{call}\n\n{definition}' if c.chance(.6) else f'{definition}\n\n{call}'
    text = lambda: f'As {name()} shows. {c.par()}'
    body = [c.pick(c.par, c.par, note, note, text, c.head, c.items)() for _ in range(c.int(2, 8))] + [note()]
    if c.chance(.3):
        body.insert(c.int(0, len(body)), c.put(c.pick(*objects)))
    notes = {'placement': 'chapterEnd', **({'chapterEndAlign': 'text'} if c.chance(.2) else {})}
    return body, c.sheet(layout=c.pick('single', 'double', 'double', 'oneAndHalf'), footnotes=notes)


def vertical(c):
    place = lambda: {'position': c.pick('top', 'bottom', 'auto', 'here')}
    figure = lambda: c.pick(c.cite, c.put)(c.figure(place(), c.pick(100, 200, 400, 600)))
    table = lambda: c.cite(c.table(c.int(2, 9), place()))
    box = lambda: c.box(c.pick('', ' placement=top', ' placement=bottom'))
    body = [c.par(20, 200)] + [c.pick(c.par, c.head, figure, figure, table, box, c.items)() for _ in range(c.int(1, 6))]
    return body, c.sized(True)


def other_sheets(c):
    place = lambda: {k: v for k, v, p in (('position', c.pick('top', 'bottom', 'auto'), .7), ('span', 'page', .3)) if c.chance(p)}
    body = [c.par(20, 160) + f' See :ref{{id="{c.figure(place(), c.pick(300, 500), width=400)}"}}.' for _ in range(c.int(1, 3))]
    if c.chance(.3):
        body.append(c.pick(':::pagebreak', ':::columnbreak'))
    body += [c.part() if c.chance(.2) else c.head(1, 2) + ' {style=s}', c.par(10, 200)]
    if c.chance(.5):
        body += [c.head(1, 2), c.par()]
    margins = {'left': mm(c.pick(12, 30)), 'bottom': mm(c.pick(15, 35))}
    styles = [{'id': 's', 'breakBefore': {'enabled': True}, 'margins': margins}]
    return body, c.sheet(layout=c.pick('single', 'double'), headingStyles=styles)


# Decision 457: listings, long tables, exercises and boxes at the foot.

def listings(c):
    config = c.sized(c.chance(.15))
    if c.chance(.3):
        config['codeStyle']['keepTogether'] = False
    if c.chance(.3):
        config['codeStyle']['fontSize'] = pt(c.pick(7, 8, 9))
    code = c.listing(3, 40, ''.join(a for a in (' title="File"', ' lines') if c.chance(.4)))
    if c.chance(.2):
        code = f':::callout{{type=note title="Box"}}\n{code}\n:::'
    return [c.par(5, 200), code, c.par()] + ([c.head(), c.par()] if c.chance(.4) else []), config


def long_tables(c):
    name = c.table(c.int(4, 50), {'position': c.pick('here', 'here', 'auto', 'top')}, **({'headerRowCount': 1} if c.chance(.4) else {}))
    body = [c.par(5, 160), c.put(name) if c.chance(.7) else c.cite(name)]
    return body + c.pick([], [c.par()], [c.par(2, 12)], [c.head(), c.par()]), {**c.sized(), 'layout': {'layoutType': 'double'}}


def exercises(c):
    body = [c.par()]
    for _ in range(c.int(1, 2)):
        kind = c.pick('open', 'choice', 'match', 'truefalse')
        pair, answer = lambda: f'- {c.words(1, 4)} -> {c.words(1, 4)}', lambda: f'- [{c.pick("x", " ")}] {c.par(2, 16)}'
        row = pair if kind == 'match' else answer
        rows = [] if kind == 'open' else [row() for _ in range(c.int(2, 20))]
        lines = f' lines={c.int(2, 60)}' if kind == 'open' else ''
        rows = '\n\n' + '\n'.join(rows) if rows else ''
        body += [f':::exercise{{type={kind}{lines}}}\n{c.par(3, 20)}{rows}\n:::', c.par()]
    return body, c.sized()


def foot_boxes(c):
    place = ' placement=' + c.pick('bottom', 'bottom', 'top')
    same = c.box(place)
    body = [c.par(5, 100)] + [same if c.chance(.5) else c.box(place) for _ in range(c.int(2, 3))]
    if c.chance(.3):
        body.insert(2, c.par(5, 40))
    return body + [c.par()], c.sized(c.chance(.8))


# Decisions 454 and 457: frames of composed pages.

def linked_frames(c, piece, count):
    first = c.pick(360, 420, 500)
    second = first if c.chance(.25) else c.pick(300, 460, 640, 700)
    lines = lambda low, high: 40 * c.int(low, high) + c.pick(0, 0, 13)
    at = {'anchor': {'to': 'trim', 'edge': 'top-left'}, 'offset': {'x': px(50), 'y': px(600)}}
    frames = [{'name': 'a', 'width': px(first), 'height': px(lines(2, 9)), 'next': 'b'},
              {'name': 'b', 'width': px(second), 'height': px(lines(2, 12)), 'placement': at}]
    if c.chance(.4):
        frames[1]['overflow'] = {'continueIn': 'next-page', 'mark': c.chance(.5)}
    if c.chance(.2):
        frames[0]['columns'] = 2
    if c.chance(.6):
        for frame in frames:
            frame['fit'] = {'shrinkText': False}
    body = join(piece() for _ in range(count)) if callable(piece) else join(piece)
    text = {'fontFamily': 'EB Garamond', 'fontSize': px(24), 'lineHeight': px(40), 'hyphenation': {'enabled': False},
            'firstLineIndent': px(0), 'textAlign': c.pick('left', 'justify')}
    config = {'pageTemplates': [{'id': 'p', 'frames': frames}], 'layout': {'layoutType': 'single'},
              'calloutStyles': [{'id': 'plain', 'keepTogether': False}], 'bodyText': text}
    return ['::::page{template=p}\n:::frame{slot=a}\n' + body + ':::\n::::'], config


def group(c):
    attrs = c.pick('', '{count=2}', '{count=3}', '{count=2 balance=false}') if c.chance(.6) else ''
    return f':::columns{attrs}\n' + join(c.par(2, 60) for _ in range(c.int(1, 4))).rstrip() + '\n:::'


def frame_columns(c):
    around = lambda: [c.par(2, 60) for _ in range(c.int(0, 2))]
    return linked_frames(c, [*around(), group(c), *around()], 0)


def frame_stories(c):
    piece = lambda: c.pick(lambda: c.par(2, 60), lambda: c.par(2, 60), lambda: f':::space{{lines={c.int(1, 4)}}}',
                           lambda: '### ' + c.words(1, 5), lambda: c.box(kind='plain', title=False), lambda: c.items(longest=12))()
    return linked_frames(c, piece, c.int(2, 6))


VERSE = ('Whose woods these are I think I know.\nHis house is in the village though;\n  He will not see me stopping here\n'
         '  To watch his woods fill up with snow.')


def contents(c):
    """The kinds of content that a frame may hold, by name."""
    box = lambda kind: lambda: c.box(kind=kind, title=False)
    of_two = lambda text: f':::columns{{count=2}}\n{text}\n\n{c.par()}\n:::'
    held = lambda text: f':::callout{{type="plain"}}\n{text}\n:::'
    choice = lambda: ':::exercise\nWhich planet is closest to the Sun?\n\n- [ ] Venus\n- [x] Mercury\n- [ ] Mars\n:::'
    verse = lambda attrs='': f':::verse{attrs}\n{VERSE}\n:::'
    figure = lambda **k: c.put(c.figure(k, 260, c.pick(None, 'The gate and the wall of the garden'), 600))
    return {
        'paragraphs': lambda: c.par() + '\n\n' + c.par(),
        'heading': lambda: c.head() + '\n\n' + c.par(),
        'list': c.items,
        'numbers': lambda: c.items(mark='1. '),
        'nested list': lambda: '- One\n  - Two\n\n    ' + c.par() + '\n- Three',
        'quote': lambda: '> ' + c.par(),
        'rule': lambda: '* * *',
        'space': lambda: ':::space{lines=2}',
        'column break': lambda: ':::columnbreak',
        'page break': lambda: ':::pagebreak',
        'formula': lambda: '$$\n\\int_0^1 x^2\\,dx = \\tfrac{1}{3}\n$$',
        'formula in the line': lambda: f'{c.words(3, 20)} $a^2 + b^2$ {c.par()}',
        'code': lambda: c.listing(2, 6),
        'long code': lambda: c.listing(14, 30),
        'numbered code': lambda: c.listing(2, 6, ' {title="gate.js" lineNumbers}'),
        'verse': verse,
        'numbered verse': lambda: verse('{numbered}'),
        'verse in a box': lambda: held(verse()),
        'figure': figure,
        'narrow figure': lambda: figure(width=.5),
        'wrapped figure': lambda: figure(wrap='left', width=.4),
        'cited figure': lambda: c.cite(c.figure({}, 260, 'The gate', 600)),
        'figure in a box': lambda: held(figure()),
        'table': lambda: c.put(c.table(c.int(2, 5))),
        'long table': lambda: c.put(c.table(c.int(10, 20))),
        'plain table': lambda: f'| A | B |\n|---|---|\n| {c.words(1, 6)} | {c.words(1, 6)} |',
        'note': c.note,
        'box': box('plain'),
        'open box': lambda: c.box(kind='open', low=80, high=160),
        'cut box': lambda: c.box(kind='cut', low=80, high=160, title=False),
        'box in columns': box('two'),
        'box in a box': lambda: held(c.box(kind='inner')),
        'box at the head': box('float'),
        'box at the foot': box('foot'),
        'empty box': lambda: ':::callout{type="plain"}\n\n:::',
        'columns': lambda: of_two(c.par()),
        'box in the columns': lambda: of_two(c.box(kind='plain')),
        'figure in the columns': lambda: of_two(figure()),
        'choice': choice,
        'choice in the columns': lambda: of_two(choice()),
        'gaps': lambda: ':::exercise\nThe Moon goes round the [[Earth]].\n:::',
        'open question': lambda: ':::exercise{type=open lines=4}\nName three rivers.\n:::',
        'matching': lambda: ':::exercise{type=match}\nJoin them.\n\n- one -> uno\n- two -> dos\n:::',
        'tab': lambda: 'Name :tab{at=end leader=rule}',
        'marks': lambda: f'**{c.words(1, 3)}** *{c.words(1, 3)}* :sup[2] `code` ==light== {c.par()}',
        'arabic': lambda: ' '.join(ARABIC[:20]),
    }


CONTENT = sorted(contents(Case('names')))
FRAMES = {
    'plain': {}, 'card': {'style': 'card'}, 'own text': {'style': 'own'},
    'foot': {'verticalAlign': 'bottom'}, 'middle': {'verticalAlign': 'middle'}, 'next': {'height': mm(28), 'next': 'b'},
    'next template': {'height': mm(28), 'overflow': {'continueIn': 'template:q'}},
    'next page': {'height': mm(28), 'overflow': {'continueIn': 'next-page', 'fromMark': 'From {page}'}},
    'columns': {'width': mm(96), 'columns': 2, 'columnGap': mm(4)},
    'auto columns': {'width': mm(96), 'height': 'auto', 'columns': 2, 'style': 'card'},
    'next columns': {'width': mm(90), 'height': mm(25), 'columns': 3, 'next': 'b'}, 'auto': {'height': 'auto'},
    'most': {'height': 'auto', 'maxHeight': mm(40), 'next': 'b'},
    'smaller': {'height': mm(30), 'fit': {'minScale': .6, 'imageMinScale': .4}},
    'smaller style': {'height': mm(30), 'style': 'card', 'fit': {'minScale': .6, 'imageMinScale': .4}},
    'right to left': {'direction': 'rtl'}, 'vertical': {'writingMode': 'vertical-rl'}, 'turned': {'height': mm(28), 'rotate': 90},
}


def framed(c, frame, pieces):
    at = lambda x, y: {'anchor': {'to': 'trim', 'edge': 'top-left'}, 'offset': {'x': mm(x), 'y': mm(y)}}
    first = {'name': 'a', 'placement': at(12, 12), 'width': mm(60), 'height': mm(80), **FRAMES[frame]}
    second = {'name': 'b', 'placement': at(12, 100), 'width': mm(60), 'height': mm(55)}
    third = {'name': 'z', 'placement': at(12, 12), 'width': mm(80), 'height': mm(80), 'flow': True}
    style = lambda name, **k: {'id': name, 'padding': {s: mm(2) for s in SIDES}, 'background': ink('#eef2f8'), **k}
    config = c.sheet(120, 170, 'single', bodyText={'fontFamily': 'EB Garamond'})
    config['page'].update(margins={s: mm(12) for s in SIDES}, dpi=300)
    config['pageTemplates'] = [{'id': 'p', 'frames': [first, second]}, {'id': 'q', 'frames': [third]}]
    border = {'enabled': True, 'color': ink('#2a6f97'), 'width': pt(1)}
    config['calloutStyles'] = [
        style('plain'), style('card', border=border), style('two', columns=2),
        style('own', body={'fontSize': pt(7), 'lineHeight': pt(9)}), style('open', keepTogether=False), style('float', placement='top'),
        style('foot', placement='bottom'), style('inner', background=ink('#ffffff')),
        style('cut', keepTogether=False, repeatTitle=True, continuesMarkerEnabled=True, title='Speech')]
    # The second frame has a text of its own when the first does not go on in it.
    other = '' if first.get('next') else f'\n\n:::frame{{slot="b"}}\n{join([c.head(1), c.par(5, 20)])}:::'
    return [f'::::page{{template="p"}}\n:::frame{{slot="a"}}\n{join(pieces)}:::{other}\n\n::::', 'After the page.'], config


def frame_content(c):
    name, frame = c.pick(*CONTENT), c.pick(*FRAMES)
    c.label = f'{name}/{frame}'
    return framed(c, frame, [c.par(5, 20), contents(c)[name](), c.par(5, 20)])


def frames(c):
    frame, made = c.pick(*FRAMES), contents(c)
    c.label = frame
    return framed(c, frame, [made[c.pick(*CONTENT)]() for _ in range(c.int(2, 6))])


def frame_titles(c):
    """Frames whose style has a title, stories that go on in a frame of another
    width, also on a named page, and things without ink one after the other."""
    made = contents(c)
    blank = lambda: c.pick('* * *', f':::space{{lines={c.int(1, 3)}}}', ':::columnbreak', ':::pagebreak', ':::numbering{format=lower-roman}')
    inked = lambda: c.pick(c.par, c.par, *(made[name] for name in (
        'heading', 'list', 'formula', 'code', 'long code', 'verse', 'figure', 'figure', 'cited figure', 'figure in a box', 'table', 'table',
        'long table', 'plain table', 'box', 'open box', 'box in a box', 'columns')))()
    looks = {'card': {}, 'head': {'title': 'Speech'}, 'again': {'title': 'Speech', 'repeatTitle': True}, 'tab': {'title': 'Speech', 'label': {'position': 'top-left'}},
             'cut': {'title': 'Speech', 'repeatTitle': True, 'continuesMarkerEnabled': True}}
    look = lambda: c.pick({}, *({'style': name} for name in looks))
    where = c.pick('page:late', 'page:late', 'page:late#z', 'next', 'next', 'next-page', 'template:q', None)
    at = lambda x, y: {'anchor': {'to': 'trim', 'edge': 'top-left'}, 'offset': {'x': mm(x), 'y': mm(y)}}
    first = {'name': 'a', 'placement': at(12, 12), 'width': mm(c.pick(50, 60, 90)), 'height': c.pick(mm(20), mm(35), mm(60), 'auto'), **look()}
    second = {'name': 'b', 'placement': at(12, 100), 'width': mm(c.pick(45, 60, 80)), 'height': mm(c.pick(25, 55)), **look()}
    third = {'name': 'z', 'placement': at(12, 12), 'width': mm(c.pick(45, 60, 95)), 'height': c.pick(mm(60), mm(110), 'auto'), 'flow': True, **look()}
    marks = {'fromMark': 'From {page}'} if c.chance(.4) else {}
    if where == 'next':
        first['next'] = 'b'
        if c.chance(.4):
            second['overflow'] = {'continueIn': c.pick('next-page', 'page:late'), **marks}
    elif where:
        first['overflow'] = {'continueIn': where, **marks}
    if c.chance(.3):
        first['fit'] = {'minScale': .6, 'imageMinScale': .4}
    config = c.sheet(120, 170, 'single', bodyText={'fontFamily': 'EB Garamond'})
    config['page'].update(margins={s: mm(12) for s in SIDES})
    config['pageTemplates'] = [{'id': 'p', 'frames': [first, second]}, {'id': 'q', 'frames': [third]}]
    style = lambda name, **k: {'id': name, 'padding': {s: mm(2) for s in SIDES}, 'background': ink('#eef2f8'), **k}
    config['calloutStyles'] = [style('plain'), style('open', keepTogether=False), style('inner', background=ink('#ffffff')),
                               *(style(name, **k) for name, k in looks.items())]
    blanks = [blank() for _ in range(c.pick(0, 0, 1, 2, 3))]
    held = [] if c.chance(.15) else [inked() for _ in range(c.int(1, 4))]
    pieces = [*blanks, *held] if c.chance(.6) else [*held[:1], *blanks, *held[1:]]
    attrs = c.pick('', '', '', f' title="{c.words(1, 4)}"', f' label="{c.words(1, 2)}"')
    c.label = f'{where}/{first.get("style", "bare")}'
    page = lambda template, body, more='': f'::::page{{template="{template}"{more}}}\n{body}\n::::'
    late = page('q', '', ' id="late"') if c.chance(.7) else page('q', f':::frame{{slot="z"}}\n{c.par(5, 20)}\n:::', ' id="late"')
    return [page('p', f':::frame{{slot="a"{attrs}}}\n{join(pieces)}:::'), 'Between the pages.', late, 'After the pages.'], config


# Decisions 455 and 456: text beside objects and holes, and closing pages.

def beside(c, holes):
    config = c.sheet(layout=c.pick('single', 'double', 'double', *(['oneAndHalf'] if holes else [])))
    width = 500 if config['layout']['layoutType'] == 'single' else 900
    config['page'] = {'width': px(width), 'height': px(600), 'margins': {s: px(50) for s in SIDES}}
    if c.chance(.3):
        config['page']['margins']['mirror'] = True
    config['layout']['gutterWidth'] = px(24)
    align = c.pick('justify', 'justify', 'left')
    config['bodyText'] = {'fontFamily': 'EB Garamond', 'fontSize': px(16), 'lineHeight': px(20), 'textAlign': align}
    config['calloutStyles'] = [{'id': 'note', 'label': {'enabled': False}, 'marginTop': px(12), 'marginBottom': px(12)}]
    if c.chance(.15):
        least = {'minTextWidth': c.pick(.3, .5, px(120)), 'minLinesBeside': c.pick(2, 4, 6)}
        config['layout']['wrap'] = {**least, 'defaultWidth': c.pick(.3, .5)}

    def wrapped(part):
        found = {'wrap': c.pick('left', 'right', 'start', 'end')} if c.chance(part) else {}
        return {**found, **({'width': c.pick(.2, .3, .5, .8)} if found and c.chance(.7) else {})}

    def box():
        attrs = ''.join(f' {k}="{v}"' for k, v in wrapped(.4 if holes else 1).items())
        return c.box(attrs, low=8, high=60, title=False)

    def figure(*places):
        placement = {'position': c.pick(*places), **wrapped(.3 if holes else 1)}
        return c.figure(placement, c.pick(60, 150, 240, 420), c.pick(None, 'The garden.'), 300)

    piece = lambda: c.pick(*[lambda: c.par(15, 130)] * 5, c.head, c.items, lambda: '> ' + c.par(20, 60), lambda: c.put(figure('here')),
                           lambda: c.cite(figure('top', 'bottom', 'auto')), box, box, lambda: '```\nlet a = 1;\nlet b = 2;\n```')()
    body = [piece() for _ in range(c.int(4, 14))] + [c.par(20, 120)]
    if holes:
        shape = lambda i: {'id': f'd{i}', 'shape': c.pick('circle', 'rect', 'ellipse', 'roundRect'), 'x': px(c.int(0, width - 60)),
                           'y': px(c.int(0, 540)), 'width': px(c.int(40, 170)),
                           'height': px(c.int(30, 190)), 'wrap': {'gap': px(c.pick(4, 10, 20))}}
        shapes = [shape(i) for i in range(c.pick(1, 1, 2))]
        pages = [{'pages': c.pick('1', '1-3', '2', '2-4'), 'die': d['id']} for d in shapes]
        config['dieCuts'] = {'shapes': shapes, 'pages': pages}
    return body, config


def two_columns(c):
    levels = {'enabled': True, 'closingBox': c.pick('last', 'off'), 'maxLinesPerHeading': c.int(1, 2), 'maxLinesBeforeLoose': 1,
              'looseParagraphs': c.chance(.8), 'maxLooseParagraphs': c.int(1, 4), 'maxTracking': c.pick(0, 10, 24), 'trailing': True,
              'fillShortColumns': c.chance(.75), 'shrinkListSpacing': c.chance(.6), 'trailingStep': 'lines', 'beforeSpan': True}
    code = lambda: '```\n' + '\n'.join(c.words(4, 4) for _ in range(c.int(2, 6))) + '\n```'
    par = lambda: c.par(18, 95)
    box = lambda kind: lambda: c.box(kind=kind, low=12, title=False)
    section = lambda: f'{c.head(2)}\n\n{par()}'
    pieces = [par] * 6 + [section] * 3 + [c.items] * 3 + [box('box'), box('top'), code, lambda: '$$\na+b=c\n$$']
    body = ['# ' + c.words(4, 4), par()] + [c.pick(*pieces)() for _ in range(c.int(5, 16))] + ([box('top')()] if c.chance(.6) else [])
    page = {'width': px(c.pick(620, 700, 820)), 'height': px(c.pick(620, 760, 900)), 'dpi': 100, 'margins': {s: px(60) for s in SIDES}}
    text = {'fontFamily': 'EB Garamond', 'fontSize': px(14), 'lineHeight': px(20), 'textAlign': c.pick('justify', 'justify', 'left'),
            'firstLineIndent': px(14), 'paragraphSpacing': c.chance(.25), 'avoidRunts': c.chance(.7), 'optimalLineBreaking': True}
    config = c.sheet(page=page, bodyText=text, headings={'fontFamily': 'EB Garamond', 'balancing': levels})
    config['layout']['gutterWidth'] = px(c.pick(20, 28))
    return body, {**config, 'calloutStyles': [{'id': 'box'}, {'id': 'top', 'placement': 'top'}]}


def arabic_marks(c):
    c.script = 'arabic'

    def piece():
        text = c.words(1, 4)
        word = c.pick(*(w for w in ARABIC if len(w) > 3))
        half = c.int(1, len(word) - 1)
        inner = f'{word[:half]}**{word[half:]}**'
        return c.pick(f'*{text}*', f'**{text}**', f'***{text}***', inner, f':mark[{text}]', f'[{text}](https://example.org/a)', '`PDF`',
                      ':ltr[Postext 12]', f':chip[{text}]', f'{word}:sup[2]', f':underline[{text}]', str(c.int(1, 99999)))

    par = lambda: ' '.join(f'{c.words(1, 6)} {piece()}{c.pick("", "", "،", ".")}' for _ in range(c.int(2, 7))) + '.'
    block = lambda: c.pick(par, par, par, lambda: '## ' + piece(), lambda: '> ' + par(), lambda: f'- {par()}\n- {par()}')()
    body = [block() for _ in range(c.int(1, 4))]
    face = c.pick('Amiri', 'Noto Naskh Arabic')
    text = {'fontFamily': face, 'fontSize': px(c.pick(16, 17.5, 20)), 'lineHeight': px(30), 'textAlign': c.pick('justify', 'left')}
    if c.chance(.5):
        text['emphasis'] = c.pick('italic', 'bold', 'color', 'overline', 'auto')
    if c.chance(.3):
        text['kashida'] = c.pick('auto', 'none')
    page = {'width': px(c.pick(420, 520, 640)), 'height': px(700), 'dpi': 96, 'margins': {s: px(50) for s in SIDES}}
    locale = c.pick('ar', 'ar', 'fa', 'ur', 'en')
    return body, c.sheet(layout='single', locale=locale, page=page, bodyText=text, headings={'fontFamily': face})


def cjk_lines(c):
    japanese = c.chance(.7)
    source = KANA if japanese else HAN

    def text(low, high):
        out, count = '', c.int(low, high)
        while len(out) < count:
            at = c.int(0, len(source) - 1)
            out += source[at:at + c.int(1, 9)]
            if c.chance(.1):
                out += c.pick('Wang', '2026—2026', 'AVATAR', ' Ty. ', ' a, e ', '100%', 'x–y')
        return out.strip()

    def rich():
        words = lambda: text(2, 9)
        piece = lambda: c.pick(f' **{words()}** ', f' *{words()}* ', f'[{words()}](https://example.org/a)', '{日本|にほん}', f':mark[{words()}]')
        return text(2, 30) + ''.join(piece() + text(2, 30) for _ in range(c.int(0, 3)))

    def note():
        c.notes += 1
        return f'{text(5, 40)}[^n{c.notes}].\n\n[^n{c.notes}]: {text(5, 60)}'

    block = lambda: c.pick(rich, rich, rich, rich, lambda: '## ' + text(3, 24), lambda: '> ' + rich(), note,
                           lambda: f'- {text(5, 60)}\n- {text(5, 60)}', lambda: f'1. {text(5, 60)}\n2. {text(5, 60)}')()
    body = [block() for _ in range(c.int(2, 6))]
    face = (c.pick('Noto Serif JP', 'Noto Sans JP', 'Klee One', 'Zen Maru Gothic', 'Shippori Mincho', 'Zen Old Mincho') if japanese
            else c.pick('Noto Serif SC', 'Noto Sans SC'))
    size = c.pick(9, 10, 12.5, 17, 24)
    font = {'fontFamily': face, 'fontSize': pt(size), 'lineHeight': pt(size * 1.6),
            'textAlign': c.pick('justify', 'justify', 'left', 'center', 'right')}
    settings = {'hangingPunctuation': c.pick('auto', 'none', 'allow', 'force')}
    if c.chance(.3):
        settings['punctuationWidth'] = c.pick('fullwidth', 'kaiming', 'lineEndHalf', 'halfwidth')
    if c.chance(.3):
        settings['compressAdjacent'] = c.chance(.5)
    return body, c.sheet(c.pick(90, 120, 160), c.pick(110, 150), c.pick('single', 'single', 'double'), bodyText=font,
                         headings={'fontFamily': face}, cjk=settings, locale='ja' if japanese else 'zh-Hans')


# For the edits: settings that meet in no other kind, and books of several chapters.

def mixed(c):
    body, config = beside(c, c.chance(.7))
    other, balanced = two_columns(c)
    config['headings'] = balanced['headings']
    if c.chance(.5):
        config['layout']['layoutType'] = 'double'
    config['calloutStyles'] += [{'id': 'box'}, {'id': 'top', 'placement': 'top'}, {'id': 'plain'}]
    if c.chance(.3):
        config['footnotes'] = {'placement': c.pick('chapterEnd', 'column')}
    if c.chance(.3):
        config['parts'] = {'page': c.chance(.5)}
    if c.chance(.2):
        config['lineNumbers'] = {'enabled': True}
    if c.chance(.3):
        config['header'] = {'elements': [{'id': 'h', 'kind': 'text', 'placement': {'anchor': {'to': 'container', 'edge': 'top'}}, 'content': c.pick('{chapterTitle} {pageNumber}', '{totalPages} / {bookTotalPages}')}]}
    width, height = config['page']['width']['value'] - 100, c.int(100, 260)
    at = {'anchor': {'to': 'trim', 'edge': 'top-left'}, 'offset': {'x': px(50), 'y': px(80 + height)}}
    frames = [{'name': 'a', 'width': px(width), 'height': c.pick(px(height), 'auto'), **c.pick({}, {'next': 'b'}, {'columns': 2})},
              {'name': 'b', 'width': px(width), 'height': px(200), 'placement': at, 'overflow': {'continueIn': 'next-page'}}]
    config['pageTemplates'] = [{'id': 'p', 'frames': frames}]
    page = lambda: f'::::page{{template=p}}\n:::frame{{slot=a}}\n{join(c.pick(c.par, c.items, c.note, c.box)() for _ in range(c.int(1, 4)))}:::\n::::'
    toc = lambda: ':::toc{levels=2}\n:::'
    rule = lambda: c.pick(':::pagebreak', ':::columnbreak', ':::space{lines=2}')
    link = lambda: c.par()[:-1] + ' :ref{id="f0"}.' if c.resources else c.par()
    more = [c.note, c.note, c.note, page, toc, rule, group, link, lambda: c.part('' if c.chance(.5) else c.par(3, 40))]
    for piece in other[1:c.int(2, 8)]:
        body.insert(c.int(0, len(body)), piece)
    for _ in range(c.int(1, 5)):
        make = c.pick(*more)
        body.insert(c.int(0, len(body)), make(c) if make is group else make())
    return body, config


def books(c):
    """Chapters of one kind, in the settings of the first of them."""
    kind = c.pick(*(k for k in KINDS if k not in ('books', 'settings', 'arabic-marks', 'cjk-lines')))
    c.label, c.chapters, config, resources = kind, [], None, []
    for n in range(c.int(2, 4)):
        part = Case(f'{kind} {c.draw()}')
        body, settings = KINDS[kind](part)
        config = config or settings
        text = join(body)
        # A resource belongs to the book.
        for r in part.resources:
            text = text.replace(f'"{r["id"]}"', f'"{r["id"]}-{n}"')
            resources.append({**r, 'id': f'{r["id"]}-{n}'})
        if c.chance(.7):
            text = f'# {part.words(1, 4)}\n\n{text}'
        c.chapters.append({'file': f'{n}.md', 'title': part.words(1, 4), 'markdown': text})
    if c.chance(.3):
        c.chapters[0]['markdown'] = ':::toc{levels=2}\n:::\n\n' + c.chapters[0]['markdown']
    c.resources = resources
    return [], config


def settings(c):
    """A few chapters under settings that count or decide over the pages of the book."""
    page = {'width': mm(c.pick(110, 150)), 'height': mm(c.pick(90, 130)), 'dpi': 150, 'mirror': c.chance(.4)}
    config = {'page': page, 'layout': {'layoutType': c.pick('single', 'double', 'double', 'oneAndHalf')}, 'headings': {}, 'footnotes': {},
              'calloutStyles': [{'id': 'note'}, {'id': 'top', 'placement': 'top'}, {'id': 'foot', 'placement': 'bottom'}],
              'bodyText': {'fontSize': pt(10), 'lineHeight': pt(13), 'textAlign': c.pick('justify', 'left')}}
    choices = [('layout', 'pullFloatsToCitation', True), ('layout', 'alignFloatsAcrossColumns', True), ('layout', 'floatsAtCitingPage', True),
               ('layout', 'columnBalancing', c.chance(.5)), ('footnotes', 'placement', c.pick('chapterEnd', 'column')),
               ('footnotes', 'numbering', c.pick('page', 'column', 'spread', 'chapter')),
               ('lineNumbers', 'enabled', True), ('headings', 'keepWithNextSpread', True), ('bodyText', 'hyphenateAcrossColumns', False),
               ('headings', 'balancing', {'fillShortColumns': True, 'closingBox': c.pick('first', 'last', 'off')}),
               ('headings', 'balancing', {'enabled': False}), ('parts', 'page', c.chance(.5)),
               ('headings', 'balancing', {'maxLinesPerHeading': c.int(1, 3), 'beforeSpan': c.chance(.5)}),
               ('header', 'elements', [{'id': 'h', 'kind': 'text', 'placement': {'anchor': {'to': 'container', 'edge': 'top'}}, 'content': c.pick('{chapterTitle} {pageNumber}', '{totalPages} / {bookTotalPages}')}]),
               ('headings', 'levels', [{'level': 1, 'breakBefore': c.pick({'parity': 'any'}, {'parity': 'odd'}, {'enabled': False}), 'span': c.pick('page', 'column')}])]
    for _ in range(c.int(1, 6)):
        section, name, value = c.pick(*choices)
        config.setdefault(section, {})[name] = value
    c.chapters, names = [], []

    def title():
        names.append(f'h{len(names)}')
        return f'{c.head()} {{#{names[-1]}}}'

    def lead():
        name = c.pick('h0', 'h1', 'h3', 'h7')
        return f'{c.words(3, 40)} {c.pick(f":ref{{id={name}}}", f":ref{{id={name} form=page}}", f"[there](#{name})")}.'

    def cited():
        name = c.figure(c.pick({}, {'span': 'page'}, {'position': 'top'}, {'position': 'bottom'}), width=c.pick(300, 700))
        return f'{c.words(3, 60)} :ref{{id="{name}"}}.'

    made = [c.par, c.par, c.par, title, title, c.items, c.note, c.note, cited, cited, lead, c.box, lambda: c.box(kind='top'),
            lambda: c.box(kind='foot'), lambda: c.par(3, 30)[:-1] + f' :index[{c.words(1, 2)}].', lambda: c.listing(1, 12),
            lambda: ':::space{lines=2}\n:::']
    count = c.pick(1, 2, 3, 4)
    for n in range(count):
        body = [c.pick(*made)() for _ in range(c.int(4, 14))]
        if c.chance(.8):
            body.insert(0, title())
        if n == 0 and c.chance(.3):
            body.insert(0, ':::toc{levels=2}\n:::')
        if n == count - 1 and c.chance(.2):
            body.append(':::index\n:::')
        if n and c.chance(.15):
            body.insert(0, c.part())
        c.chapters.append({'file': f'{n}.md', 'title': c.words(1, 4), 'markdown': join(body)})
    return [], config


def passages(c):
    """Words that what stands around them reads: colons, first words, terms, tabs, lines that are counted."""
    page = {'width': mm(c.pick(90, 130)), 'height': mm(c.pick(80, 110)), 'dpi': 150}
    body = {'fontSize': pt(10), 'lineHeight': pt(13)}
    for name, value in (('colonListRoom', 'line'), ('keepColonWithList', False), ('avoidWidowsInLists', False), ('hyphenateAcrossColumns', False),
                        ('snapTopToGrid', True), ('firstLineIndent', pt(0)), ('textAlign', 'left')):
        if c.chance(.2):
            body[name] = value
    config = {'page': page, 'layout': {'layoutType': c.pick('single', 'double', 'double')}, 'bodyText': body, 'math': {'keepWithLeadIn': c.chance(.4)},
              'headings': {'balancing': {'enabled': c.chance(.5)}},
              'paragraphStyles': [{'id': 'entry', 'fontStyle': 'italic'}, {'id': 'close', 'keepWithNext': True}]}
    if c.chance(.4):
        config['lineNumbers'] = {'enabled': True, 'every': c.pick(1, 5)}
    if c.chance(.5):
        words = c.pick('{firstMark.entry} {lastMark.entry}', '{firstMark.h2}', '{chapterTitle}', '{sectionTitle} {pageNumber}')
        config['header'] = {'elements': [{'id': 'h', 'kind': 'text', 'placement': {'anchor': {'to': 'container', 'edge': 'top'}}, 'content': words}]}
    colon = lambda: c.par(3, 30)[:-1] + c.pick(':', ':', '.', ' : ', ':*', '')
    rows = lambda low, high: '\n'.join(c.pick('', '  ') + c.words(3, 9) for _ in range(c.int(low, high)))
    verse = lambda: ':::verse\n' + '\n\n'.join(rows(2, 5) for _ in range(c.int(1, 3))) + '\n:::'
    lead = lambda: colon() + '\n\n' + c.pick(lambda: c.items(), verse, lambda: '$$a+b$$', lambda: c.items(mark='1. '), c.box, c.par)()
    styled = lambda: f':::paragraphs{{style={c.pick("entry", "close")}}}\n' + '\n\n'.join(f'**{c.words(1, 2)}.** {c.par(3, 25)}' for _ in range(c.int(1, 5))) + '\n:::'
    columns = lambda: ':::columns{count=2}\n' + c.pick(c.items, lambda: c.par() + '\n\n' + c.par(), lead)() + '\n:::'
    names = 'delta', 'ebb', 'none'
    terms = lambda: ':::terms\ndelta:\n  short: D.\n  long: Delta of a river\nebb:\n  term: ebb\n  description: The tide goes out.\n:::'
    marked = lambda: f'{c.words(2, 30)} :mark[{c.words(1, 3)}] {c.words(1, 5)} :gls{{{c.pick(*names)}}} {c.words(1, 9)} :tab {c.int(1, 99)}'
    seen = lambda: f':::when{{audience={c.pick("teacher", "student")}}}\n{c.par()}\n:::\n:::otherwise\n{c.par()}\n:::'
    nested = lambda: c.par(3, 20)[:-1] + ':\n\n- ' + colon() + '\n  - ' + c.par(3, 9) + '\n  - ' + c.par(3, 9) + '\n- ' + c.par(3, 20)
    made = [lead, lead, lead, lead, nested, verse, styled, columns, marked, marked, seen, terms, c.head, c.head, c.par, c.par, c.note,
            lambda: ':::space\n:::', lambda: ':::glossary\n:::']
    return [c.pick(*made)() for _ in range(c.int(6, 22))], config


KINDS = {
    'before-part': before_part, 'formulas': formulas, 'closing-tables': closing_tables, 'wide-titles': wide_titles, 'parts': parts,
    'part-text': part_text, 'chapter-notes': chapter_notes, 'vertical': vertical, 'other-sheets': other_sheets, 'listings': listings,
    'long-tables': long_tables, 'exercises': exercises, 'foot-boxes': foot_boxes, 'frame-content': frame_content, 'frames': frames,
    'frame-stories': frame_stories, 'frame-columns': frame_columns, 'frame-titles': frame_titles, 'wrap': lambda c: beside(c, False), 'holes': lambda c: beside(c, True),
    'two-columns': two_columns, 'arabic-marks': arabic_marks,
    'cjk-lines': cjk_lines, 'mixed': mixed, 'books': books, 'settings': settings, 'passages': passages,
    'note-figures': note_figures, 'medley': medley,
}


def case(kind, seed, n):
    key = f'{kind} {seed}/{n}'
    c = Case(key)
    body, config = KINDS[kind](c)
    more = {'about': c.label} if hasattr(c, 'label') else {}
    if hasattr(c, 'chapters'):
        more['chapters'] = c.chapters
    return {'key': key, 'markdown': join(body), 'config': config, 'resources': c.resources, **more}


def main():
    if sys.argv[1:] == ['--kinds']:
        print('\n'.join(KINDS))
        return
    if len(sys.argv) != 5 or sys.argv[1] not in KINDS:
        sys.exit(__doc__)
    kind, count, seed, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
    with open(out, 'w', encoding='utf-8') as file:
        file.writelines(json.dumps(case(kind, seed, n), ensure_ascii=False) + '\n' for n in range(count))


if __name__ == '__main__':
    main()
