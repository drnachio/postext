"""A grid of small documents for no-loss.py: what may stand near the end of a
column, in every order that a chapter can have it."""
import itertools, random

from documents import RIVER, mm, pt

SENTENCE = ' '.join(RIVER)
SENTENCE = SENTENCE[0].upper() + SENTENCE[1:] + '.'


def words(count):
    text = ' '.join(itertools.islice(itertools.cycle(RIVER), count))
    return text[0].upper() + text[1:] + '.'


def figure(name, height):
    svg = (f"<svg xmlns='http://www.w3.org/2000/svg' width='700' height='{height}' viewBox='0 0 700 {height}'>"
           f"<rect width='700' height='{height}' fill='#446688'/></svg>")
    return {'id': name, 'typeId': 'figure', 'kind': 'svg', 'svg': {'source': svg, 'width': 700, 'height': height}, 'placement': {}}


def table(name, rows):
    cells = [[{'content': f'{word} {n}'} for word in ('Tide', 'Boat', 'Hill')] for n in range(rows)]
    return {'id': name, 'typeId': 'table', 'kind': 'table', 'table': {'model': {'rows': cells}}, 'placement': {}}


RESOURCES = {'figure': lambda: figure('figure', 200), 'tall': lambda: figure('tall', 500), 'table': lambda: table('table', 4)}


def box(kind, count):
    return f':::callout{{type="{kind}" title="Tide"}}\n{words(count)}\n:::'


def code(rows):
    return '```\n' + '\n'.join(f'let v{n} = {n};' for n in range(rows)) + '\n```'


# What each letter of a document writes.
BLOCKS = {
    'p': SENTENCE, 'P': words(70), 's': 'The evening tide.', 't': '## The hills', 'u': '### The sea',
    'l': '\n'.join(f'- {words(n)}' for n in (29, 12, 3)), 'c': code(2), 'C': code(6),
    'f': box('foot', 8), 'F': box('foot', 58), 'h': box('top', 8), 'H': box('top', 58), 'b': box('note', 8), 'B': box('note', 58),
    'r': '::resource{id="figure"}', 'R': '::resource{id="tall"}', 'T': '::resource{id="table"}',
    'i': 'As :ref{id="figure"} shows, ' + SENTENCE[0].lower() + SENTENCE[1:], 'n': 'The tide[^n].\n\n[^n]: ' + words(20),
    '1': ':::space{lines=1}\n:::', '2': ':::space{lines=2}\n:::', '3': ':::space{lines=3}\n:::', '_': '',
}

LAYOUTS = ('single', 'double', 'double', 'oneAndHalf')
HEIGHTS = (90, 100, 110, 130, 160)
SIZES = ((10, 13), (8, 12))
BEFORE = ('_', 's', 'p', 'pp', 'P', 'Pp', 'PP', 'C', 'h', 'f', 'l', 'b')
TITLES = ('_', 't', 't', 'tu', 'u')
SPACES = ('_', '_', '1', '2', '3')
OBJECTS = ('_', 'f', 'F', 'h', 'H', 'b', 'B', 'c', 'C', 'r', 'R', 'T', 'i', 'n', 'l')
AFTER = ('_', 'p', 'P', 'l', 'u', 'up', 'b', 'C', 'f', 'pt', 'Pf')
AXES = (LAYOUTS, HEIGHTS, SIZES, BEFORE, TITLES, SPACES, OBJECTS, SPACES, AFTER, (False, False, True))


def case(seed, n):
    draw = random.Random(f'small {seed}/{n}').random
    layout, height, (size, leading), before, titles, above, thing, below, after, two = (axis[int(draw() * len(axis))] for axis in AXES)
    letters = ''.join((before, titles, above, thing, below, after)).replace('_', '')
    chapter = lambda text: '\n\n'.join(BLOCKS[letter] for letter in text) + '\n'
    config = {
        'page': {'sizePreset': 'custom', 'width': mm(140), 'height': mm(height), 'dpi': 150}, 'layout': {'layoutType': layout},
        'bodyText': {'fontFamily': 'EB Garamond', 'fontSize': pt(size), 'lineHeight': pt(leading)}, 'headings': {'fontFamily': 'EB Garamond'},
        'locale': 'en', 'calloutStyles': [{'id': 'foot', 'placement': 'bottom'}, {'id': 'top', 'placement': 'top'}, {'id': 'note'}],
        'codeStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400, 'titleStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400}},
    }
    named = {'r': 'figure', 'i': 'figure', 'R': 'tall', 'T': 'table'}
    resources = [RESOURCES[name]() for name in sorted({named[letter] for letter in letters if letter in named})]
    out = {'key': f'small {seed}/{n}', 'letters': f'{layout} {height} {size}/{leading} {letters}{"+" if two else ""}',
           'markdown': chapter(letters), 'config': config, 'resources': resources}
    if two:
        # The same as a chapter of a book, with another one after it.
        out['markdown'] = '\n'
        out['chapters'] = [{'file': f'{n}.md', 'title': 'T', 'markdown': text} for n, text in enumerate((chapter(letters), chapter('tp')))]
    return out
