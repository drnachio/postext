"""Small documents for no-loss.py with the settings and blocks that small.py
does not have.

DRAWN has kinds that are put together at random: parts, sections with sheets
of their own, vertical and Arabic text, the settings that keep lines together,
the balance of columns, narrow side columns and three or four columns, notes,
titles and objects across the page, floating objects alone, and many blocks.

FULL has one short pattern each, with every value of its axes. With seed 0 the
number of a document counts through them, and `size` tells how many there are.
Any other seed draws the values, the length of the first text and the page.
"""
import random, re

from documents import ARABIC, RIVER, mm, pt
from small import BLOCKS, box, code, figure, table, words


def verse(*counts):
    return '\n'.join(words(n)[:-1] for n in counts)


def fence(name, text):
    return f':::{name}\n{text}\n:::' if text else f':::{name}\n:::'


def wide(kind, count):
    return box(kind, count).replace('title="Tide"', 'title="Wide"')


# The figures by letter: name, height and placement.
FIGURES = {
    'r': ('figure', 200, {}), 'R': ('tall', 500, {}), 'X': ('huge', 1300, {}), 'y': ('par', 150, {'position': 'paragraph'}),
    'q': ('ftop', 300, {'position': 'top'}), 'Q': ('fbot', 300, {'position': 'bottom'}), 'x': ('fhere', 300, {'position': 'here'}),
    'w': ('wide', 250, {'span': 'page'}), 'W': ('widetop', 400, {'span': 'page', 'position': 'top'}),
    'Y': ('widebot', 300, {'span': 'page', 'position': 'bottom'}),
}
B = {
    **BLOCKS,
    'v': fence('verse', verse(5, 7, 6, 4)), 'V': fence('verse', '\n\n'.join([verse(5, 7, 6)] * 3)),
    'm': '$$\n\\frac{a}{b} = c\n$$', 'k': words(12)[:-1] + ':',
    'o': '\n'.join(f'{n}. {words(count)}' for n, count in enumerate((9, 14, 4, 20, 6), 1)),
    'g': '> ' + words(30), 'G': fence('columns{count=2}', words(30) + '\n\n' + words(24)),
    'a': fence('part{number=I title="The part"}', ''), 'A': fence('part{number=II title="The part"}', words(40)),
    'd': '# The chapter', 'e': '# The section {style=s}', 'E': '## The section {style=s}',
    'I': '### A title of many words that runs over the end of the first line of its column',
    'j': ':::pagebreak', 'J': ':::columnbreak',
    'z': fence('exercise{type=open lines=5}', words(9)),
    'Z': fence('exercise{type=choice}', words(9) + '\n\n' + '\n'.join(f'- [{"x" if n == 1 else " "}] {words(5)}' for n in range(5))),
    'N': words(20)[:-1] + '[^m].\n\n[^m]: ' + words(70),
    'O': fence('callout{type="note" title="Out"}', words(14) + '\n\n' + box('note', 10) + '\n\n' + words(8)),
    'S': fence('callout{type="note" title="List"}', BLOCKS['l']), 'U': fence('callout{type="note" title="Code"}', code(5)),
    'D': wide('wide', 20), 'K': wide('wide', 110), 'L': wide('widetop', 40), 'M': wide('widefoot', 40),
    '4': fence('numbering{format=lower-roman}', ''), '5': fence('terms', 'delta:\n  short: D.\n  long: Delta'),
    '6': fence('toc{levels=2}', ''),
    **{letter: f'::resource{{id="{name}"}}' for letter, (name, _, _) in FIGURES.items()},
}


def resources(letters):
    """The figures and the table that some blocks name."""
    out = []
    for letter in set(letters) | ({'r'} if 'i' in letters else set()):
        if letter in FIGURES:
            name, height, placement = FIGURES[letter]
            out.append({**figure(name, height), 'placement': placement})
            if len(name) % 2:
                out[-1]['caption'] = 'The caption of a figure in some words'
    if 'T' in letters:
        out.append(table('table', 4))
    return sorted(out, key=lambda r: r['id'])


SPACES = ['', '', '', '1', '2', '3']
TITLES = ['', 't', 't', 't', 'tu', 'u', 'I']
FLOW = ['p', 'P', 'l', 'C', 'c', 'b', 'B', 'f', 'F', 'h', 'H', 'r', 'R', 'T', 'i', 'n']
BEFORE = ['', 's', 'p', 'pp', 'P', 'Pp', 'PP', 'Ps', 'PPp', 'l', 'C', 'b', 'h', 'f', 'nP']
AFTER = ['', 'p', 'P', 'l', 'u', 'up', 'b', 'C', 'f', 'pt', 'Pf', 'tP']


def drawn(draw, objects, count=None):
    """Some text, titles with an object and spaces around it, and more text."""
    pick = draw.choice
    out = pick(BEFORE)
    for _ in range(count or pick([1, 1, 2, 2, 3])):
        out += pick(TITLES) + pick(SPACES) + pick(objects) + pick(SPACES)
    return out + pick(AFTER)


def settings(draw):
    pick = draw.choice
    size, leading = pick(((10, 13), (8, 12), (9, 11)))
    layout = pick(('single', 'double', 'double', 'oneAndHalf'))
    return {
        'page': {'sizePreset': 'custom', 'width': mm(pick([110, 140, 150])), 'height': mm(pick([90, 100, 115, 130, 160])), 'dpi': 150},
        'layout': {'layoutType': layout},
        'bodyText': {'fontFamily': 'EB Garamond', 'fontSize': pt(size), 'lineHeight': pt(leading)},
        'headings': {'fontFamily': 'EB Garamond'}, 'locale': 'en',
        'calloutStyles': [{'id': 'foot', 'placement': 'bottom'}, {'id': 'top', 'placement': 'top'}, {'id': 'note'}, {'id': 'wide', 'span': 'page'},
                          {'id': 'widetop', 'span': 'page', 'placement': 'top'}, {'id': 'widefoot', 'span': 'page', 'placement': 'bottom'}],
        'headingStyles': [{'id': 's', 'breakBefore': {'enabled': True}, 'margins': {'left': mm(pick([12, 30])), 'bottom': mm(pick([15, 35]))}}],
        'codeStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400, 'titleStyle': {'fontFamily': 'Open Sans', 'fontWeight': 400}},
    }


def parts(draw):
    pick, config = draw.choice, settings(draw)
    text = drawn(draw, FLOW + ['q', 'Q', 'v'], pick([1, 2]))
    text += pick(['a', 'a', 'A', 'ja', 'Ja', '2a', 'ta', 'fa', 'ha', 'na', 'ra']) + drawn(draw, FLOW + ['a'], pick([1, 2]))
    own = config['parts'] = {}
    if draw.random() < .4:
        own['page'] = False
    if draw.random() < .4:
        own['breakAfter'] = {'enabled': draw.random() < .3, 'parity': pick(['any', 'odd', 'always-even'])}
    if draw.random() < .3:
        own['breakBefore'] = {'parity': pick(['any', 'odd', 'even', 'always-odd'])}
    return text, config


def sections(draw):
    pick, config = draw.choice, settings(draw)
    text = drawn(draw, FLOW + ['q', 'Q', 'w'], pick([1, 2])) + pick(['', '', 'j', 'J', '2', 'f', 'n', 't']) + pick('eEe')
    text += drawn(draw, FLOW, 1) + pick(['', 'd', 't', 'e', 'E']) + pick(['p', 'P', 'b', '2b'])
    style = config['headingStyles'][0]
    if draw.random() < .5:
        style['layout'] = {'layoutType': pick(['single', 'double', 'oneAndHalf'])}
    if draw.random() < .3:
        style['sectionEnd'] = 'heading'
    if draw.random() < .3:
        style['breakBefore'] = {'enabled': True, 'parity': pick(['odd', 'even'])}
    if draw.random() < .2:
        style['breakBefore'] = {'enabled': False}
    return text, config


def vertical(draw):
    config = settings(draw)
    config['layout']['writingMode'] = 'vertical-rl'
    config['page']['binding'] = 'right'
    return drawn(draw, FLOW + ['q', 'Q', 'w', 'W', 'v', 'o', 'D'], draw.choice([1, 2, 3])), config


def rtl(draw):
    config = settings(draw)
    config['locale'], config['direction'] = 'ar', 'rtl'
    family = draw.choice(['Amiri', 'Noto Naskh Arabic'])
    config['bodyText'].update(fontFamily=family, lineHeight=pt(17))
    config['headings']['fontFamily'] = family
    return drawn(draw, FLOW + ['q', 'Q', 'w', 'v', 'o', 'D', 'N'], draw.choice([1, 2, 3])), config


def keep(draw):
    pick, config = draw.choice, settings(draw)
    titles, body, listing, boxes = config['headings'], config['bodyText'], config['codeStyle'], config['calloutStyles']
    changes = [
        lambda: titles.update(keepWithNext=False), lambda: titles.update(keepWithNextSpread=pick([True, False])),
        lambda: body.update(avoidOrphans=False, avoidWidows=False), lambda: body.update(orphanMinLines=3, widowMinLines=3),
        lambda: body.update(avoidWidowsInLists=False, avoidOrphansInLists=False), lambda: body.update(keepColonWithList=False),
        lambda: body.update(shortListSplit=pick(['avoid', 'allow', 'warn'])), lambda: listing.update(keepTogether=False),
        lambda: boxes[2].update(keepTogether=False), lambda: boxes[0].update(keepTogether=False),
        lambda: boxes[2].update(keepTogether=True, splitMinLines=3), lambda: body.update(paragraphSpacing=True),
        lambda: titles.update(snapToGrid=False), lambda: titles.update(marginTop=pt(20), marginBottom=pt(9)),
        lambda: body.update(avoidRunts=False), lambda: body.update(hyphenateAcrossColumns=False),
        lambda: config.update(tableStyle={'splitInline': pick([True, False])}),
    ]
    for _ in range(pick([1, 2, 3])):
        pick(changes)()
    return drawn(draw, FLOW + ['q', 'k', 'o', 'v', 'm', 'S', 'U'], pick([1, 2, 3])), config


def balance(draw):
    pick, config = draw.choice, settings(draw)
    titles = config['headings']
    titles['balancing'] = pick([
        {'enabled': False}, {'enabled': False}, {'maxLinesPerHeading': 1}, {'maxLinesPerHeading': 3, 'beforeSpan': True},
        {'closingBox': 'off'}, {'closingBox': 'last'}, {'closingBox': 'first'}, {'fillShortColumns': True}])
    if draw.random() < .35:
        config['layout']['columnBalancing'] = False
    if draw.random() < .4:
        titles['levels'] = [{'level': 2, 'span': 'page'}]
    return drawn(draw, FLOW + ['w', 'D', 'K', 'o', 'v', 'm', 'S'], pick([1, 2, 3])), config


def gutters(draw):
    pick, config = draw.choice, settings(draw)
    layout = config['layout']
    layout['gutterWidth'] = mm(pick([1, 12, 20, 30]))
    if draw.random() < .5:
        layout.update(layoutType='multiple', columnCount=pick([3, 3, 4]))
        config['page']['width'] = mm(pick([150, 200]))
    elif draw.random() < .6:
        layout.update(layoutType='oneAndHalf', sideColumnPercent=pick([20, 30, 45]), sideColumnSide=pick(['left', 'right', 'inner', 'outer']))
    if draw.random() < .2:
        layout['columnRule'] = {'enabled': True}
    return drawn(draw, FLOW + ['q', 'Q', 'w', 'D', 'S', 'U', 'o', 'G'], pick([1, 2, 3])), config


def notes(draw):
    pick, config = draw.choice, settings(draw)
    place = pick(['chapterEnd', 'chapterEnd', 'column'])
    config['footnotes'] = {'placement': place, **pick([{}, {}, {'chapterEndAlign': 'text'}, {'chapterEndAlign': 'foot'}])}
    text = pick(['n', 'N', 'nN', 'Pn', 'PN', 'pPN']) + drawn(draw, FLOW, pick([1, 2]))
    return text + pick(['', '', '', '2', 't', 'f', 'f2']), config


def across(draw):
    """Titles, figures and boxes across the page."""
    pick, config = draw.choice, settings(draw)
    level = pick([1, 2])
    more = pick([{}, {}, {'hidden': True}, {'spanBreak': False}, {'spanBreak': True}])
    config['headings']['levels'] = [{'level': level, 'span': 'page', **more}]
    if draw.random() < .2:
        config['layout'].update(layoutType='multiple', columnCount=3)
    text = pick(['d', '', 'dp', 'dP']) + drawn(draw, FLOW + ['w', 'W', 'Y', 'D', 'K', 'L', 'M', 'd', 'D', 'L', 'M'], pick([1, 2, 3]))
    return text + pick(['', 'd', 'dp', 'D']), config


def floats(draw):
    """Objects that leave the text, with little or no text."""
    pick, config = draw.choice, settings(draw)
    layout = config['layout']
    for name in ('pullFloatsToCitation', 'floatsAtCitingPage', 'alignFloatsAcrossColumns', 'hugClosingFloats', 'footFloatRow', 'floatsUnderOpener'):
        if draw.random() < .2:
            layout[name] = pick([True, False])
    if draw.random() < .25:
        layout['maxTopFraction'] = pick([.3, .5, .8])
    if draw.random() < .25:
        layout['floatShrink'] = {'minScale': .6}
    objects = ['X', 'R', 'q', 'Q', 'w', 'W', 'Y', 'x', 'r', 'i', 'T', 'F', 'H', 'y']
    return pick(['', '', 'p', 't', 'tp']) + drawn(draw, objects, pick([2, 3, 4, 5])), config


def blocks(draw):
    config = settings(draw)
    objects = ['v', 'V', 'm', 'o', 'k', 'kl', 'km', 'kv', 'kb', 'g', 'G', 'z', 'Z', 'O', 'S', 'U', '4', '5', '6', 'j', 'J', 'D', 'y', 'x']
    return drawn(draw, objects, draw.choice([1, 2, 3])), config


# Each kind with the name that starts its numbers.
DRAWN = {
    'grid-parts': (parts, 'parts'), 'grid-sections': (sections, 'sections'), 'grid-vertical': (vertical, 'vertical'), 'grid-rtl': (rtl, 'rtl'),
    'grid-keep': (keep, 'keep'), 'grid-balance': (balance, 'balance'), 'grid-gutters': (gutters, 'gutters'), 'grid-notes': (notes, 'notes'),
    'grid-across': (across, 'wide'), 'grid-floats': (floats, 'alone'), 'grid-blocks': (blocks, 'mixb'),
}

LAYOUTS = ('single', 'double')
FLOATING = [{'id': 'foot', 'placement': 'bottom'}, {'id': 'top', 'placement': 'top'}]
QUIET = {
    '4': B['4'], '5': B['5'], 'numbering': fence('numbering', ''), 'space0': fence('space{lines=0}', ''), 'r': B['r'], 'h': B['h'],
    'index': fence('index', ''), '6': B['6'], 'glossary': fence('glossary', ''), 'when': fence('when{audience=teacher}', 'A b c.'),
    'references': fence('references', ''), 'para': 'A b c.',
}
B.update({name: text for name, text in QUIET.items() if len(name) > 1})
B['sea'] = '## The sea'


def between(thing, order, before, after):
    """Something without text of its own between two titles."""
    parting = {'sd': ['2', thing], 'ds': [thing, '2'], 'd': [thing]}[order]
    return [before, 't', *parting, *(['sea'] if after == 't' else []), 60], {}


def titled(before, space, thing, layout):
    """A title across the page that does not break it."""
    config = {'layout': {'layoutType': layout}, 'headings': {'levels': [{'level': 2, 'span': 'page', 'spanBreak': False}]}, 'calloutStyles': FLOATING[:1]}
    return [before or 'd', 't', space, thing], config


def crossing(before, space, figure_, title, thing):
    """A figure across the page over what stands at a foot."""
    return [before, space, figure_, title, thing], {'calloutStyles': FLOATING}


def kept(before, space, titles, things, layout):
    """Titles, a space and what follows them, at every depth."""
    return [before, *titles, space, *things], {'layout': {'layoutType': layout}, 'calloutStyles': FLOATING}


def ending(before, space, after, layout, levels):
    """A space at the end of a column or of a page."""
    return ['d', before, space, *after], {
        'layout': {'layoutType': layout}, 'headings': {'levels': [{'level': 1, 'span': 'page'}]} if levels else {},
        'headingStyles': [{'id': 's', 'breakBefore': {'enabled': True}, 'margins': {'left': mm(12)}}], 'calloutStyles': [{'id': 'wide', 'span': 'page'}]}


# The pattern, the height of the page and the values of each axis.
FULL = {
    'full-between': (between, 110, (tuple(QUIET), ('sd', 'ds', 'd'), range(0, 121, 6), ('t', 'P'))),
    'full-titles': (titled, 110, ((0, 20, 40, 70, 100, 140, 200), ('', '1', '2', '3'), tuple('cCbBpPSUlfGr'), LAYOUTS)),
    'full-wide': (crossing, 130, ((3, 20, 40, 70, 100), ('', '1', '2', '3'), tuple('wYW'), ('', 't', 'u'), tuple('fFhQqbC'))),
    'full-kept': (kept, 110, (range(20, 150, 10), ('', '1', '2'), ('t', 'tu'), ('C', 'c', 'b', 'rb', 'hC', 'fC', 'h2C', 'U'), (*LAYOUTS, 'oneAndHalf'))),
    'full-ending': (ending, 110, ((3, 20, 50, 80), tuple('123'), ('d', 'dp', 'j', 'jp', 'a', 'ap', 'E', 'Ep', 'Jp', 'tp', 'D', 'Dp'), LAYOUTS, (False, True))),
}
KINDS = (*DRAWN, *FULL)


def size(kind):
    """How many documents seed 0 has of a kind of FULL."""
    count = 1
    for axis in FULL[kind][2]:
        count *= len(axis)
    return count


def patterned(kind, seed, n):
    pattern, height, axes = FULL[kind]
    page = {'width': mm(120), 'height': mm(height)}
    values = []
    if seed:
        draw = random.Random(f'{kind} {seed}/{n}')
        for axis in axes:
            # A length of text can be any number between those of the axis.
            count = isinstance(axis[-1], int) and not isinstance(axis[-1], bool)
            values.append(draw.randint(axis[0], axis[-1]) if count else draw.choice(axis))
        page = {'width': mm(draw.choice([100, 120, 140])), 'height': mm(height + draw.choice([-20, -7, 0, 9, 25]))}
    else:
        for axis in reversed(axes):
            n, at = divmod(n, len(axis))
            values.insert(0, axis[at])
    given, config = pattern(*values)
    given = [part for part in given if part]
    text = '\n\n'.join(words(part) if isinstance(part, int) else B[part] for part in given) + '\n'
    name = ' '.join(str(v).replace(' ', '') if v != '' else '-' for v in values)
    if seed:
        name += f' {page["width"]["value"]}x{page["height"]["value"]}'
    return name, text, {'page': page, **config}, resources([p for p in given if isinstance(p, str) and len(p) == 1])


def arabic(text):
    """The words of a text in Arabic, and its marks and names as they are."""
    known = {word: ARABIC[n % len(ARABIC)] for n, word in enumerate(dict.fromkeys(RIVER))}
    word = lambda found: known.get(found[0].lower(), found[0])
    return '\n'.join(line if line.startswith((':::', '::', '```', 'let')) else re.sub(r'\b[A-Za-z]+\b(?=[ .,\n]|$)', word, line)
                     for line in text.split('\n'))


def case(kind, seed, n):
    key = f'{kind} {seed}/{n}'
    if kind in FULL:
        name, text, config, named = patterned(kind, seed, n)
        return {'key': key, 'letters': name, 'markdown': text, 'config': config, 'resources': named}
    make, name = DRAWN[kind]
    draw = random.Random(f'{name} {seed}/{n}')
    letters, config = make(draw)
    # Each note is called once.
    seen = set()
    letters = ''.join(c for c in letters if c not in 'nN' or not (c in seen or seen.add(c)))
    text = lambda some: '\n\n'.join(B[letter] for letter in some) + '\n'
    show = arabic if config.get('direction') == 'rtl' else str
    two = draw.random() < .3
    page = config['page']
    out = {'key': key, 'letters': f'{config["layout"]["layoutType"]} {page["width"]["value"]}x{page["height"]["value"]} {letters}{"+" if two else ""}',
           'markdown': show(text(letters)), 'config': config, 'resources': resources(letters)}
    if two:
        # The same as a chapter of a book, with another one after it.
        after = draw.choice(['tp', 'P', '2p', 'bP', 'dp', 'fp'])
        out['markdown'] = '\n'
        out['chapters'] = [{'file': f'{i}.md', 'title': 'T', 'markdown': show(text(some))} for i, some in enumerate((letters, after))]
    return out
