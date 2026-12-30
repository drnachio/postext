#!/usr/bin/env python3
"""Compare two files of document trees, field by field.

    compare.py REFERENCE NATIVE [PATH] [--rows N]

A line of each file is {"key", "tree"}. The report counts, for each field,
the places where it differs, is missing or is only in the second file, with
the first case. PATH shows the first differences under one field.

What the two engines may write in their own way is settled first: the names
of the blocks, and where a word of one look is cut in pieces.
"""
import collections, json, math, re, sys

# Internal composition details excluded from the visual comparison.
COMPOSER = {'bandCapped', 'trailingCap', 'runtFix', 'balancing', 'snappedToGrid', 'dirty', 'iterationCount',
            'gridRefused', 'headFloatFoot', 'forcedBreak', 'regainsGrid', 'headingNumber', 'wordOverflow',
            'statementEdges', 'unprinted', 'justifiedSpaceLimitRatio', 'layoutKey', 'exclusions', 'lineNumberMarks', 'lastLineNumber', 'lineNumberRestarted',
            'titleBreaks', 'titleLength', 'gridBalancing'}
# Numbers that only say which parts belong together.
GROUPS = {'contentIndex', 'containerId', 'calloutPath'}
FACES = ('boldFontString', 'italicFontString', 'boldItalicFontString', 'boldColor', 'italicColor', 'refColor')
NAMED = {'id', 'ownerId', 'blockId', 'childIds'}
NUMBER = r'-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?'
DRAWN = re.compile(f'(?:{NUMBER}|[A-Za-z]|[\\s,])+')
FONT = re.compile(r'(\d+\.\d+|\d+)px')


# The number of a passage or of a reading in its block. It only joins the
# parts of one, and 1.x counts the other annotations between them too.
PASSAGES = {'charStyle', 'ruby'}
MARKED = {'properName', 'bookTitle'}


def rounded(v):
    """A value by which findings can be put in order, whatever the type of its numbers."""
    return f'{v:.3f}' if isinstance(v, (int, float)) else json.dumps(v, sort_keys=True)


def near(a, b):
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) <= 0.01
    if isinstance(a, str) and isinstance(b, str):
        if a.lower() == b.lower() and a.startswith('#'):
            return True
        if 'px' in a and 'px' in b:
            # There is no weight 0. 1.x writes it, and Rust writes the lightest.
            f = lambda s: re.sub(r'(^| )[01] (?=[\d.]+px)', r'\g<1>1 ', FONT.sub(lambda m: f'{float(m[1]):.3f}px', s)).replace('400 ', '')
            return f(a) == f(b)
    if isinstance(a, str) and isinstance(b, str) and a[:1] == b[:1] == 'M' and DRAWN.fullmatch(a) and DRAWN.fullmatch(b):
        # The path of a drawing, with its numbers written in full or not.
        parts = [re.findall(NUMBER + '|[A-Za-z]', s) for s in (a, b)]
        same = lambda x, y: x == y or not x.isalpha() and not y.isalpha() and near(float(x), float(y))
        return len(parts[0]) == len(parts[1]) and all(map(same, *parts))
    return a == b


def spaced(parts):
    """Blanks that stand together, such as the room between scripts beside a
    space of the text. 1.x adds them, and Rust writes one after the other."""
    look = lambda p: {k: v for k, v in p.items() if k not in ('text', 'width', 'autospace')}
    out = []
    for p in parts:
        last = out[-1] if out else {}
        if p['kind'] == last.get('kind') == 'space' and look(p) == look(last):
            out[-1] = {**last, 'text': last['text'] + p['text'], 'width': last['width'] + p['width']}
        else:
            out.append(p)
    return out


def join(parts, order):
    """Pieces of a word that look the same are one piece, with the order in
    which the pieces are painted."""
    out, homes = [], []
    for p in parts:
        # The places of the signs that make letters longer count from the
        # start of their piece.
        look = {k: v for k, v in p.items() if k not in ('text', 'width', 'sourceText', 'kashida')}
        if out and p['kind'] in ('text', 'space') and set(look) <= PLAIN and look == out[-1][0]:
            if 'sourceText' in p or 'sourceText' in out[-1][1]:
                out[-1][1]['sourceText'] = out[-1][1].get('sourceText', out[-1][1]['text']) + p.get('sourceText', p['text'])
            if 'kashida' in p:
                before = len(out[-1][1]['text'])
                out[-1][1]['kashida'] = out[-1][1].get('kashida', []) + [before + k for k in p['kashida']]
            out[-1][1]['text'] += p['text']
            out[-1][1]['width'] += p['width']
        else:
            out.append((look, dict(p)))
        homes.append(len(out) - 1)
    order = list(dict.fromkeys(homes[i] for i in order or () if i < len(homes)))
    return [p for _, p in out], order if order != sorted(order) else None


PLAIN = {'kind', 'bold', 'italic', 'href', 'fontString', 'color', 'level', 'rtl', 'tracking', 'charStyle',
         'refResourceId', 'lang', 'script', 'baselineShift', 'inserted', 'refAnchor', 'refPageIndex', 'pageLink', 'scriptContext'}


def chip(v):
    """The words of a box in the line. 1.x cuts them at every space. What a
    blank hides is never painted: Rust does not tell it (ADR 408)."""
    v = dict(v)
    words = ''.join(r['text'] for r in v['runs'])
    if v.get('blank') or not words.strip():
        return {k: x for k, x in v.items() if k not in ('runs', 'order', 'paddingX', 'sourceOffsets')}
    runs = []
    for r in v['runs']:
        # The font tells the weight and the slant, and the box has its colour.
        # A space paints nothing: it is as the words before it.
        if 'color' in v or not r['text'].strip() and not runs:
            r = {k: x for k, x in r.items() if k not in ('bold', 'italic')}
        if not r['text'].strip() and runs and r.get('rtl') == runs[-1].get('rtl'):
            r = {**runs[-1], 'text': r['text'], 'width': r['width']}
        runs.append({**r, 'kind': 'text'})
    runs, order = join(runs, v.pop('order', None))
    v['runs'] = [{k: x for k, x in r.items() if k != 'kind'} for r in runs]
    if order:
        v['paint'] = order
    return v


def passages(parts):
    """The marked stretches of a line, whatever the pieces of its words."""
    found, at, out = collections.OrderedDict(), 0, []
    for p in parts:
        p = dict(p)
        for k in ('mark', 'strike', 'underline'):
            m = p.pop(k, None)
            if m is None:
                continue
            row = found.setdefault((k, m['id']), [at + m.get('from', 0), 0, m.get('style')])
            row[1] = at + m.get('to', len(p['text']))
        # A use of the glossary has the same number in all its pieces.
        g = p.pop('gloss', None)
        if g is not None:
            row = found.setdefault(('gloss', json.dumps({k: v for k, v in g.items() if k not in ('from', 'to')}, sort_keys=True)), [at + g.get('from', 0), 0, None])
            row[1] = at + g.get('to', len(p['text']))
        at += len(p['text'])
        out.append(p)
    return out, [[k, n, *row] if k == 'gloss' else [k, *row] for (k, n), row in found.items()]


def painted(b):
    """The segments of a block with the font and the colour that they are painted in."""
    def one(s):
        bold, italic = s.get('bold'), s.get('italic')
        key = 'boldItalicFontString' if bold and italic else 'boldFontString' if bold else 'italicFontString' if italic else ''
        ink = b.get('refColor') if 'refResourceId' in s else None
        ink = ink or (b.get('boldColor') if bold else b.get('italicColor') if italic else None) or b['color']
        if not s['text'].strip():
            # The script selects the forms of letters and signs. A space has none.
            s = {k: x for k, x in s.items() if k != 'scriptContext'}
        return {**s, 'fontString': s.get('fontString') or b.get(key) or b['fontString'], 'color': s.get('color') or ink}
    lines = [{**l, 'segments': [one(s) for s in l.get('segments', [])]} for l in b['lines']]
    return {**{k: x for k, x in b.items() if k not in FACES}, 'lines': lines}


names = collections.defaultdict(dict)


def place(d):
    r = d['bbox']
    return d['kind'], round(r['y']), round(r['x']), round(r['width'])


def surfaces(blocks):
    """The places that a box paints. A surface with sides or corners of its
    own is one box in 1.x and the shapes of its ink in Rust."""
    def area(d):
        r = drawn(d)
        return r['x'], r['y'], r['x'] + r['width'], r['y'] + r['height']
    def shaped(d):
        box = d.get('box', {})
        return d['kind'] == 'path' and 'elementId' not in d or 'borderRadiiPx' in box or 'borderSides' in box or d['kind'] == 'box' and 'clip' in d
    out, held, homes = [], [], []
    for d in blocks:
        flat = d['kind'] == 'box' and not d.get('box', {}).get('borderWidthPx') and 'elementId' not in d
        if not flat and not shaped(d):
            out.append(d)
            continue
        a = area(d)
        inside = [i for i, h in enumerate(held) if a[0] >= h[0] - 1 and a[1] >= h[1] - 1 and a[2] <= h[2] + 1 and a[3] <= h[3] + 1]
        if inside:
            # A border reaches past the surface that it goes round.
            i = inside[0]
            h = held[i] = (*map(min, held[i][:2], a[:2]), *map(max, held[i][2:], a[2:]))
            homes[i]['bbox'] = {'x': h[0], 'y': h[1], 'width': h[2] - h[0], 'height': h[3] - h[1]}
            continue
        if flat:
            out.append(d)
            continue
        held.append(a)
        out.append({'kind': 'surface', 'bbox': drawn(d), **({'ex': True} if 'ex' in d else {})})
        homes.append(out[-1])
    return out


def connected(d):
    """A line with marks at its ends. 1.x names them, and its painters draw
    the shapes that Rust writes as paths."""
    def circle(x, y, size, ink, width=0):
        return {'x': x, 'y': y, 'sizePx': size, 'color': ink, 'widthPx': width}
    def named(m):
        if m['kind'] in ('dot', 'ring'):
            return circle(m['x'], m['y'], m['sizePx'], m['color'], m.get('widthPx', 0))
        x, y, size, (dx, dy) = m['x'], m['y'], m['sizePx'], (math.cos(m['angle']), math.sin(m['angle']))
        if m['kind'] == 'bar':
            ends = sorted((round(x - n * dy * size / 2, 4), round(y + n * dx * size / 2, 4)) for n in (1, -1))
            return {'bar': ends[0] + ends[1], 'color': m['color'], 'widthPx': m['widthPx']}
        # The tip of an arrow and its base, 0.7 of its length.
        half = 0.35 * size
        base = [(x - dx * size - n * dy * half, y - dy * size + n * dx * half) for n in (1, -1)]
        return {'tip': [x, y], 'base': sorted(base)[0] + sorted(base)[1], 'color': m['color']}
    def shaped(i):
        path = i['subpaths'][0] if i['subpaths'] else []
        points = [(c['x'], c['y']) for c in path if 'x' in c]
        ops = ''.join(c['op'] for c in path)
        if len(i['subpaths']) != 1 or len({*i, 'subpaths'}) != 2:
            return None
        if ops == 'MCCCCZ':
            low, high = (tuple(f(p[n] for p in points) for n in (0, 1)) for f in (min, max))
            width = i.get('stroke', {}).get('widthPx', 0)
            ink = i['stroke']['color'] if width else i['fill']
            return circle((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, high[0] - low[0] + width, ink, width)
        if ops == 'ML' and set(i['stroke']) == {'color', 'widthPx'}:
            ends = sorted((round(x, 4), round(y, 4)) for x, y in points)
            return {'bar': ends[0] + ends[1], 'color': i['stroke']['color'], 'widthPx': i['stroke']['widthPx']}
        if ops == 'MLLZ' and 'fill' in i:
            base = sorted(points[1:])
            return {'tip': list(points[0]), 'base': base[0] + base[1], 'color': i['fill']}
    if 'markers' in d:
        return {**d, 'markers': [named(m) for m in d['markers']]}
    if d['kind'] != 'pathGroup' or not d['items'] or 'stroke' not in d['items'][0] or 'fill' in d['items'][0]:
        return d
    ends = [shaped(i) for i in d['items'][1:]]
    if not ends or None in ends:
        return d
    line = {k: v for k, v in d.items() if k != 'items'}
    return {**line, **d['items'][0], 'kind': 'path', 'markers': ends}


def inked(d):
    """The colours of a path with their opacity in them, a pattern of dashes
    in pairs, and a group of one path as that path."""
    if d['kind'] == 'pathGroup':
        rest = {k: v for k, v in d.items() if k != 'items'}
        items = [inked({'kind': 'path', **i}) for i in d['items']]
        if len(items) == 1:
            return {**rest, **items[0]}
        return {**rest, 'items': [{k: v for k, v in i.items() if k != 'kind'} for i in items]}
    if d['kind'] != 'path':
        return d
    def seen(color, part):
        part = 1 if part is None else part
        whole = color + 'ff' if len(color) == 7 else color
        alpha = round(int(whole[7:9], 16) * part)
        return whole[:7].lower() + ('' if alpha == 255 else f'{alpha:02x}')
    d = dict(d)
    part = d.pop('fillOpacity', None)
    if 'fill' in d:
        d['fill'] = seen(d['fill'], part)
    elif part is not None:
        d['fillOpacity'] = part
    if 'stroke' in d:
        pen = dict(d['stroke'])
        pen['color'] = seen(pen['color'], pen.pop('opacity', None))
        if len(pen.get('dash', ())) % 2:
            pen['dash'] = pen['dash'] * 2
        d['stroke'] = pen
    return d


def drawn(d):
    """The box of the ink of a path. That of 1.x holds the handles of its
    curves, which reach past the circles that it draws in six pieces."""
    if d['kind'] != 'path':
        return d['bbox']
    points = []
    for c in (c for s in d['subpaths'] for c in s if 'x' in c):
        end = c['x'], c['y']
        if c['op'] == 'C':
            a, way = points[-1], [n / 32 for n in range(1, 32)]
            hold = (c['x1'], c['y1']), (c['x2'], c['y2'])
            curve = lambda t, n: (1 - t) ** 3 * a[n] + 3 * t * (1 - t) * ((1 - t) * hold[0][n] + t * hold[1][n]) + t ** 3 * end[n]
            points += [(curve(t, 0), curve(t, 1)) for t in way]
        points.append(end)
    pen = d.get('stroke', {}).get('widthPx', 0) / 2
    low, high = (tuple(f(p[n] for p in points) for n in (0, 1)) for f in (min, max))
    return {'x': low[0] - pen, 'y': low[1] - pen, 'width': high[0] - low[0] + 2 * pen, 'height': high[1] - low[1] + 2 * pen}


def unseen(d):
    """An element that paints nothing: a box without a colour, a border or a
    shadow, and the outline of a cut, which is in the cuts of the page."""
    if d['kind'] == 'box':
        return 'elementId' not in d and not set(d) - {'kind', 'bbox', 'box'} and not any(
            v for k, v in d['box'].items() if k not in ('borderColor', 'borderRadiusPx', 'borderRadiiPx'))
    return d['kind'] == 'path' and 'dieCut' in d and not {'fill', 'stroke', 'effects'} & set(d)


def tinted(d):
    """A box filled with a colour without opacity paints nothing."""
    fill = d.get('box', {}).get('backgroundColor')
    if not isinstance(fill, str) or not re.fullmatch('#[0-9a-fA-F]{6}00', fill):
        return d
    return {**d, 'box': {k: v for k, v in d['box'].items() if k != 'backgroundColor'}}


def bordered(d):
    """All painters ask for the colour and the width of a border. 1.x writes
    one without the other."""
    box = d.get('box')
    if not box or box.get('borderColor') and box.get('borderWidthPx') or 'borderSides' in box:
        return d
    return {**d, 'box': {k: v for k, v in box.items() if k not in ('borderColor', 'borderWidthPx')}}


def ruled(d):
    """The ink of a rule: as thick as it says, from the start of its box. A
    rule is only level or upright, whatever word it was given."""
    if d['kind'] != 'rule':
        return d
    side = 'height' if d['direction'] == 'horizontal' else 'width'
    return {**d, 'direction': 'horizontal' if side == 'height' else 'vertical', 'bbox': {**d['bbox'], side: d['thicknessPx']}}


def indented(d):
    """1.x moves the box of a text set from the right by its indent, and Rust
    moves its lines in the box. The ink is at the same place."""
    if d['kind'] != 'text' or d.get('clip') or 'attr' not in d or not d.get('lines'):
        return d
    r, by = d['bbox'], min(l.get('xOffset', 0) for l in d['lines'])
    if by <= 0.01:
        return d
    lines = [{**l, 'xOffset': l['xOffset'] - by} for l in d['lines']]
    return {**d, 'lines': lines, 'bbox': {**r, 'x': r['x'] + by, 'width': r['width'] - by}}


def cut(d):
    """A text is cut at the edges of its box only where it passes them. 1.x
    also says so of the texts that fit, such as each row of ideographs. The
    tracking after the last letter is no ink. Plain capitals and figures stay
    under 0.78 em, accents under 0.86 em, and ideographs in the square of the
    letter, which 1.x crops where the line is as high as the letter."""
    if d['kind'] != 'text' or not d.get('clip') or 'vertical' in d or 'truncated' in d:
        return d
    size = float(FONT.search(d['fontString'])[1])
    r, after = d['bbox'], d.get('letterSpacingPx', 0)
    top = lambda l: (0.78 if re.fullmatch('[A-Za-z0-9 ]*', l['text']) else 0.79 if re.fullmatch('[\u3000-\u9fff—]*', l['text']) else 0.86) * size
    fits = all(r['y'] <= l['baselineY'] - top(l) and l['baselineY'] + 0.2 * size <= r['y'] + r['height'] + 0.5
               and l['xOffset'] >= -0.01 and l['xOffset'] + l['width'] - after <= r['width'] + 0.5 for l in d['lines'])
    return {**d, 'clip': False} if fits else d


def plain(d):
    """The runs of a line that looks as its block does say nothing more. The
    space where a line is divided paints nothing."""
    if d['kind'] != 'text' or 'lines' not in d:
        return d
    look = lambda r: near(r.get('fontString', d['fontString']), d['fontString']) and near(r.get('color', d['color']), d['color'])
    rows = [{k: x for k, x in l.items() if k != 'runs' or not all(map(look, x))} for l in d['lines']]
    rows = [{**l, 'text': l['text'].rstrip(' ')} if n + 1 < len(rows) and 'runs' not in l else l for n, l in enumerate(rows)]
    return {**d, 'lines': rows}


def worded(d):
    """A text of a design by the places of its words."""
    if d['kind'] != 'text' or d.get('clip') or 'attr' in d or 'elementId' in d:
        return d
    x = d['bbox']['x']
    rows = [{**{k: v for k, v in r.items() if k != 'xOffset'}, 'x': x + r['xOffset']} for r in d['lines']]
    top = min((r['baselineY'] for r in rows), default=d['bbox']['y'])
    box = {'x': min((r['x'] for r in rows), default=x), 'y': top, 'width': 0, 'height': 0}
    return {**{k: v for k, v in d.items() if k != 'artifact'}, 'lines': rows, 'bbox': box}


def grouped(floats):
    """Floats in the order of their places. The content of a box follows it."""
    out = []
    for f in floats:
        if out and f.get('containerId') is not None and f['type'] != 'callout' and f['containerId'] == out[-1][0].get('containerId'):
            out[-1].append(f)
        else:
            out.append([f])
    out.sort(key=lambda g: (round(g[0]['bbox']['y']), round(g[0]['bbox']['x']), g[0]['type']))
    return [f for g in out for f in g]


def framed(page):
    """The blocks of the frames of a template, in the order of its frames.
    1.x writes a frame when it is laid: those that push others come first, and
    it names a block by the first frame of its story."""
    held = {b['id']: b for b in page.get('floats', [])}
    frames, blocks = [], []
    for n, f in enumerate(page['composed']['frames']):
        frames.append({**f, 'blockIds': [f'{n}-{i}' for i in range(len(f['blockIds']))]})
        blocks += [held.pop(i) for i in f['blockIds'] if i in held]
    rest = [b for b in page.get('floats', []) if b['id'] in held]
    return {**page, 'composed': {**page['composed'], 'frames': frames}, 'floats': blocks + grouped(rest)}


def ranked(tree):
    """The marks of the parts by how many blocks of the text stand before them.
    Their numbers are only compared with those of the blocks, and 1.x counts
    fences that print nothing."""
    blocks = [b for p in tree['pages'] for c in p.get('columns', []) for b in c['blocks']]
    blocks += [b for p in tree['pages'] for b in p.get('floats', [])]
    known = {b['contentIndex'] for b in blocks if 'contentIndex' in b}
    marks = [{**m, 'afterContentIndex': sum(n <= m['afterContentIndex'] for n in known)} for m in tree['partMarks']]
    return {**tree, 'partMarks': marks}


def around(path):
    """The sides of a closed outline, without the corner where the pen starts
    and the way it goes: all readers fill it, and PDF strokes it whole."""
    sides, at, first = [], None, None
    dot = lambda x, y: (round(x, 1) + 0., round(y, 1) + 0.)
    for step in path:
        if step['op'] == 'Z':
            to, bends = first, ()
        else:
            to = dot(step['x'], step['y'])
            bends = tuple(dot(step[f'x{i}'], step[f'y{i}']) for i in (1, 2) if f'x{i}' in step)
        if step['op'] == 'M':
            first = to
        elif to != at:
            sides.append(min((at, *bends, to), (to, *bends[::-1], at)))
        at = to
    return [str(s) for s in sorted(sides, key=str)]


def converted(tree):
    """1.x says that a table or a picture of plain Markdown is on the page of
    the text after it. Rust names the page that holds it."""
    pages = {}
    for page in tree['pages']:
        for b in [b for c in page['columns'] for b in c['blocks']] + page.get('floats', []):
            if 'resourceBlock' in b:
                pages.setdefault(b['resourceBlock']['resource']['id'], page['index'])
    known = lambda w: w['kind'] == 'gfmConverted' and w.get('resourceId') in pages
    if any(map(known, tree.get('contentWarnings', ()))):
        found = [{**w, 'pageIndex': pages[w['resourceId']]} if known(w) else w for w in tree['contentWarnings']]
        return {**tree, 'contentWarnings': found}
    return tree


def unwrapped(blocks):
    """1.x puts a page-wide picture of the text in an empty box of its own, to
    use the layout of boxes. The box has no design and no settings, and a
    reader draws the picture without it."""
    own = {b['containerId'] for b in blocks if isinstance(b, dict)
           and (b.get('callout') or {}).get('styleId') == '__postext-span-embed' and not b['designOverlay']['blocks']}
    if not own:
        return blocks
    # The box also gives the picture the empty map of a text without letters.
    held = ('containerId', 'sourceMap', 'plainPrefixLen')
    return [{k: x for k, x in b.items() if k not in held or b.get('containerId') not in own} for b in blocks
            if not (b.get('containerId') in own and b['type'] == 'callout')]


def measured(v, key=''):
    """The width of letters of no size. 1.x divides by it, and its file says
    null where Rust has a millionth of a pixel."""
    if isinstance(v, dict):
        return {k: measured(x, k) for k, x in v.items()}
    if isinstance(v, list):
        return [measured(x, key) for x in v]
    return 0 if v is None and key in LENGTHS else v


LENGTHS = {'x', 'y', 'width', 'height', 'xOffset', 'baseline', 'baselineY', 'justifiedSpaceRatio', 'dx', 'dy'}
UNTOLD = {'bulletOffsetX', '—'}


def settle(v):
    if isinstance(v, list):
        v = unwrapped(v)
        return [settle(x) for x in v]
    if not isinstance(v, dict):
        return v
    out = {}
    if 'partMarks' in v and 'pages' in v:
        v = ranked(v)
    if 'pages' in v:
        # The name of the edition is what the host asked for, not the layout.
        v = measured({k: x for k, x in v.items() if k != 'editionLocale'})
    if 'pages' in v and v.get('warnings'):
        # 1.x has a list of its own for a box too deep for its column. Native has one list.
        told = [*v.get('contentWarnings', ()), *v['warnings']]
        v = {**{k: x for k, x in v.items() if k != 'warnings'}, 'contentWarnings': told}
    if 'pages' in v and 'contentWarnings' in v:
        v = converted(v)
    if 'frames' in (v.get('composed') or {}):
        v = framed(v)
    if 'frames' in v and v.get('decoration', {}).get('blocks') == []:
        v = {k: x for k, x in v.items() if k != 'decoration'}  # Only dies, which the page has.
    if v.get('paragraphStyleId', '').startswith('__postext-ex'):
        v = {**{k: x for k, x in v.items() if k != 'paragraphStyleId'}, 'ex': True}
    if v.get('callout', {}).get('styleId', '').startswith('__postext-ex'):
        # A drawn part is found by its place. Its words and lines have no name.
        style = re.sub(r'-(match|grid|area)-\d+(-(t|sc|c)\d+)?$', r'-\1', v['callout']['styleId'])
        bare = lambda d: {k: x for k, x in d.items() if k not in ('elementId', 'sourceStart', 'sourceEnd', 'sourceText', 'sourceMap', 'sourcePrefixLen')}
        # 1.x gives no colour to the words of a matching exercise and to the
        # letters of a grid, which its designs paint black. Rust sets them in
        # the colour of the text (ADR 409).
        ink = lambda d: {'word': True} if d['kind'] == 'text' else {}
        over = {**v['designOverlay'], 'blocks': [{**bare(d), **ink(d), **({'clip': False} if d['kind'] == 'text' else {'ex': True})} for d in v['designOverlay']['blocks']]}
        v = {**v, 'ex': True, 'callout': {**v['callout'], 'styleId': style}, 'designOverlay': over}
    if 'bulletChip' in v:
        v = {k: x for k, x in v.items() if k != 'bulletColor'}  # The label has its own.
    if v.get('bulletText') == '':
        v = {k: x for k, x in v.items() if k not in ('bulletFontString', 'bulletColor', 'bulletY')}  # Nothing is painted.
    if 'glossEntry' in v:
        # Its numbers lead to their pages only in Rust.
        lines = [{**l, 'segments': [{k: x for k, x in s.items() if k != 'pageLink'} for s in l['segments']]} for l in v['lines']]
        v = {**v, 'lines': lines}
    if 'lines' in v and 'textAlign' in v:
        for k in PASSAGES | MARKED:
            names[k].clear()  # They are counted in each block.
        v = painted(v)
    if 'rotation' in (v.get('resourceBlock') or {}):
        # A turned figure is painted from the corner and the size in its rotation.
        # 1.x gives its block the whole room that it keeps, Rust its own box.
        v = {**{k: x for k, x in v.items() if k != 'lines'}, 'bbox': {k: x for k, x in v['bbox'].items() if k in ('y', 'height')}}
    for k, x in v.items():
        if k in NAMED and isinstance(v.get('type'), str) and k == 'id' or k in ('blockId', 'childIds', 'ownerId'):
            continue
        if k in COMPOSER:
            continue
        if k in GROUPS:
            seen = names[k]
            one = lambda n: seen.setdefault(n, len(seen))
            x = [one(n) for n in x] if isinstance(x, list) else one(x)
        if k in PASSAGES and isinstance(x, dict) and 'id' in x:
            seen = names[k]
            x = {**x, 'id': seen.setdefault(x['id'], len(seen))}
        if k in MARKED and isinstance(x, int):
            x = names[k].setdefault(x, len(names[k]))
        if k in ('textAlign', 'fontString', 'color') and v.get('type') in ('resource', 'callout'):
            continue  # It has no lines.
        if k in ('contentWarnings', 'configWarnings'):
            kinds = collections.defaultdict(list)
            for w in x:
                kinds[w['kind']].append(w)
            rank = lambda w: (w.get('sourceStart', -1), w.get('pageIndex', -1), sorted((i, rounded(y)) for i, y in w.items()))
            x = {n: sorted(w, key=rank) for n, w in kinds.items()}
        if k == 'lines' and v.get('hidden') and v.get('type') == 'heading' and not v['bbox']['height']:
            x = [' '.join(line['text'] for line in x)]  # Never painted: only its words are read.
        if k == 'callout':
            # The editor also needs childIds and innerRect. Its references are
            # local to each tree. Check them against the emitted blocks in
            # postext-engine/tests/document_tree.rs and the Sandbox selection suite.
            x = {i: y for i, y in x.items() if i in ('styleId', 'part', 'continued')}
        if k == 'designOverlay':
            seen = [ruled(bordered(tinted(d))) for d in x['blocks'] if not unseen(d)]
            x = {**x, 'blocks': sorted((worded(plain(indented(cut(connected(inked(d)))))) for d in surfaces(seen)), key=place)}
        if k == 'floats' and 'composed' not in v:
            x = grouped(x)
        if k == 'svg' and ('viewBox' in v or 'items' in v):
            continue  # The markup of a drawing. Its paths are compared.
        if k == 'warnings' and 'minTextPx' in v:
            continue  # They are among the findings of the book.
        if k in ('header', 'footer'):
            # A running text without words paints nothing.
            seen = [b for b in x['blocks'] if not unseen(b) and (b['kind'] != 'text' or 'box' in b or any(r['text'] for r in b['lines']))]
            if not seen:
                continue
            x = {**x, 'blocks': seen}
        if k == 'bodyFlex':
            continue  # Room for a later pass. No reader of the tree has one.
        if k == 'decoration' and not x['blocks']:
            continue  # It paints nothing.
        if k == 'outline' and 'holes' in v:
            x = [around(path) for path in x]
        if k == 'order':
            continue  # Settled with the segments.
        if k == 'chip' and 'runs' in x:
            x = chip(x)
        if k == 'blocks' and 'bbox' in v:
            x = [ruled(bordered(tinted(plain(cut(connected(inked(d))))))) if 'kind' in d else d for d in x if 'kind' not in d or not unseen(d)]
        if k == 'segments':
            # No reader paints the look of a space.
            x = [{i: y for i, y in s.items() if i not in ('bold', 'italic', 'color', 'fontString')} if s['kind'] == 'space' and 'leader' not in s else s for s in x]
            x, found = passages(x)
            x, order = join(x if v.get('order') else spaced(x), v.get('order'))
            if order:
                out['order'] = order
            if found:
                out['passages'] = found
        out[k] = settle(x)
    return out


class Report:
    def __init__(self, only):
        self.rows = collections.defaultdict(lambda: [0, set(), None])
        self.seen = collections.Counter()
        self.only, self.shown = only, 0

    def add(self, path, how, a, b, key):
        row = self.rows[path, how]
        row[0] += 1
        row[1].add(key)
        row[2] = row[2] or (key, str(a)[:70], str(b)[:70])
        if self.only and path.startswith(self.only) and self.shown < 40:
            self.shown += 1
            print(f'{path} {how} [{key}]\n   1.x  {str(a)[:300]}\n   Rust {str(b)[:300]}')

    def walk(self, a, b, path, key):
        self.seen[path] += 1
        if isinstance(a, dict) and isinstance(b, dict):
            if 'lines' in a and 'lines' in b and len(set(a.get('sourceMap', ()))) == 1 and len(set(b.get('sourceMap', ()))) == 1:
                # A row that the book writes. Its lines are given the row or a
                # piece of it, and 1.x counts its characters in several ways.
                places = ('sourceStart', 'sourceEnd', 'plainStart', 'plainEnd')
                line = lambda l: {k: x for k, x in l.items() if k not in places} if isinstance(l, dict) else l
                bare = lambda d: {**d, 'sourceMap': d['sourceMap'][:1], 'lines': [line(l) for l in d['lines']]}
                a, b = bare(a), bare(b)
            if a.get('kind') == b.get('kind') == 'surface' and 'ex' in a and all(abs(x - y) <= 0.9 for x, y in zip(a['bbox'].values(), b['bbox'].values())):
                # 1.x writes the dots of an exercise in hundredths of a point,
                # which makes them longer than wide, with a line of 0.1 points.
                return
            if 'baselineY' in a and 'runs' in b and 'runs' not in a and len({(r['fontString'].split('px')[0], r.get('color')) for r in b['runs']}) == 1 and near(a['text'], ''.join(r['text'] for r in b['runs'])):
                # The letters that the face lacks. Rust names the face that
                # draws them, and 1.x leaves it to its painter.
                b = {k: x for k, x in b.items() if k != 'runs'}
            if a.get('lines') and isinstance(b.get('lines'), list) and b['lines'] and isinstance(b['lines'][-1], dict) and a.get('sourceEnd', 0) > b.get('sourceEnd', 0) == b['lines'][-1].get('sourceEnd') and not b['lines'][-1]['isLastLine']:
                a = {**a, 'sourceEnd': b['sourceEnd']}  # The rest of the paragraph is in the next column (ADR 408).
            if 'hyphenated' in a and a.get('text') and a.get('sourceStart', -1) == a.get('sourceEnd') == b.get('sourceStart') != b.get('sourceEnd'):
                a = {**a, 'sourceEnd': b['sourceEnd']}  # A line within one citation (ADR 408).
            if isinstance(a.get('lines'), list) and isinstance(b.get('lines'), list) and len(a['lines']) == len(b['lines']):
                # A line that starts within the words of a reference. Rust
                # gives it the reference, and 1.x what follows (ADR 408).
                rows = [dict(l) if isinstance(l, dict) else l for l in b['lines']]
                for before, x, y in zip(a['lines'], a['lines'][1:], rows[1:]):
                    if all(isinstance(l, dict) for l in (before, x, y)) and before.get('sourceEnd') == x.get('sourceStart', 0) and before.get('sourceStart', 0) <= y.get('sourceStart', 0) < x.get('sourceStart', 0):
                        y['sourceStart'] = x['sourceStart']
                b = {**b, 'lines': rows}
            if 'declaredRect' in a and 'declaredRect' in b and re.search(r'\[([2-9]|\d\d+)\]', a.get('name') or ''):
                # The later rows of a grid of modules: 1.x gives their final
                # place, and Rust the one of the template (ADR 391).
                b = {**b, 'declaredRect': {**b['declaredRect'], 'y': a['declaredRect']['y']}}
            gap = a.get('numberSeparator', '')
            if a.get('type') == 'heading' and len(gap) > 1 and gap.isspace() and a.get('plainPrefixLen', 0) - b.get('plainPrefixLen', 0) == len(gap) - 1:
                # Several blanks after the number stand as one in the line. 1.x
                # counts them all, and its passages end before the title does.
                bare = lambda d: {**{k: x for k, x in d.items() if k not in ('plainPrefixLen', 'sourceStart', 'sourceEnd')}, 'lines': [{k: x for k, x in l.items() if k not in ('sourceStart', 'sourceEnd')} for l in d['lines']]}
                a, b = bare(a), bare(b)
            if a.get('kind') == 'unknownResourceId' and a.get('sourceStart') == b.get('sourceStart') and a.get('sourceEnd', 0) > b.get('sourceEnd', 0):
                a = {**a, 'sourceEnd': b['sourceEnd']}  # 1.x ends a bare `@name` at the next brace.
            if 'word' in a and a.get('color') == '#000000':
                a = {**a, 'color': b.get('color')}
            if a.get('converged') is False:
                a = {**a, 'converged': b.get('converged')}  # 1.x gives up after some passes.
            if 'exercises' in a and len(a['exercises']) == len(b.get('exercises', ())):
                # 1.x counts from the end of the front matter, and not from the start of the file.
                starts = [y.get('sourceStart', 0) - x.get('sourceStart', 0) for x, y in zip(a['exercises'], b['exercises'])]
                if len(set(starts)) == 1 and starts[0] > 0:
                    a = {**a, 'exercises': [{**x, 'sourceStart': y['sourceStart']} for x, y in zip(a['exercises'], b['exercises'])]}
            if str(a.get('styleId')).startswith('__postext-ex') and 'sourceOffsets' in a and 'sourceOffsets' not in b:
                # A number, a box to tick or a word of a bank, which the book sets.
                a = {k: x for k, x in a.items() if k != 'sourceOffsets'}
            if len(set(a.get('sourceOffsets', ()))) < len(a.get('sourceOffsets', ())):
                # 1.x loses count after an ideographic space: two letters are at one place.
                a, b = ({k: x for k, x in d.items() if k != 'sourceOffsets'} for d in (a, b))
            asked = {'glyphFallback', 'glyphFallbackAt'}
            if asked & set(b.get('contentWarnings', ())) and not asked & set(a.get('contentWarnings', ())):
                # The reference has no way to ask a font for its letters.
                rest = {k: x for k, x in b['contentWarnings'].items() if k not in asked}
                b = {**{k: x for k, x in b.items() if k != 'contentWarnings'}, **({'contentWarnings': rest} if rest else {})}
            if 'startRow' in a and not a.get('continued') and not b.get('continued'):
                a = {**a, 'startRow': b.get('startRow')}  # Before or after the header.
            if 'refPageIndex' in b and 'refPageIndex' not in a:
                # 1.x knows the page only in the books that print one. A host
                # finds the others by the name of the place.
                b = {k: x for k, x in b.items() if k != 'refPageIndex'}
            if 'attrSources' in b and 'attrSources' not in a:
                # 1.x writes them on some of the titles.
                b = {k: x for k, x in b.items() if k != 'attrSources'}
            if a.get('ex') and 'lines' in a and 'lines' in b:
                # The parts of an exercise. 1.x places them where the exercise
                # opens, and Rust where their words are.
                a, b = ({k: x for k, x in d.items() if k not in ('ex', 'sourceStart', 'sourceEnd', 'sourceMap')} for d in (a, b))
                # An area to write in gives the count of its lines.
                bare = lambda ls: [{k: x for k, x in l.items() if k not in ('sourceStart', 'sourceEnd')} for l in ls] if isinstance(ls, list) else ls
                a, b = {**a, 'lines': bare(a['lines'])}, {**b, 'lines': bare(b['lines'])}
            if 'attrSources' in a and 'attrSources' in b:
                # Nor all of them: a name after `#` and a value without quotes
                # can have no place in 1.x.
                a, b = a, {**b, 'attrSources': {k: x for k, x in b['attrSources'].items() if k in a['attrSources']}}
            if any(k in a and a[k] is None for k in UNTOLD):
                # The place of a mark and the reach of a dash of no size,
                # which 1.x cannot tell.
                a = {k: b.get(k) if k in UNTOLD and x is None else x for k, x in a.items()}
            for k in a:
                if k in b:
                    self.walk(a[k], b[k], f'{path}.{k}', key)
                else:
                    self.add(f'{path}.{k}', 'missing', a[k], None, key)
            for k in b:
                if k not in a:
                    self.add(f'{path}.{k}', 'extra', None, b[k], key)
        elif isinstance(a, list) and isinstance(b, list):
            if a and isinstance(a[0], (int, float)):
                if len(a) != len(b) or not all(map(near, a, b)):
                    self.add(path, 'differs', a, b, key)
                return
            if len(a) != len(b):
                self.add(path, 'length', len(a), len(b), key)
            for x, y in zip(a, b):
                self.walk(x, y, path + '[]', key)
        elif not near(a, b):
            self.add(path, 'differs', a, b, key)


def main():
    args = sys.argv[1:]
    rows = 60
    if '--rows' in args:
        i = args.index('--rows')
        rows = int(args[i + 1])
        del args[i:i + 2]
    report = Report(args[2] if len(args) > 2 else None)
    equal = total = 0
    with open(args[0]) as one, open(args[1]) as two:
        for a, b in zip(one, two):
            a, b = json.loads(a), json.loads(b)
            assert a['key'] == b['key'], (a['key'], b['key'])
            total += 1
            before = sum(r[0] for r in report.rows.values())
            a['tree'].pop('blocks', None)
            if b['tree'] is None:
                report.add('', 'error', None, b.get('error'), a['key'])
                continue
            names.clear()
            one = settle(a['tree'])
            names.clear()
            report.walk(one, settle(b['tree']), '', a['key'])
            equal += sum(r[0] for r in report.rows.values()) == before
    print(f'{equal} of {total} trees are equal')
    if not report.only:
        order = sorted(report.rows.items(), key=lambda r: -len(r[1][1]))
        for (path, how), (n, keys, first) in order[:rows]:
            print(f'{len(keys):5} {n:7} {path} {how}  {first}')


if __name__ == '__main__':
    main()
