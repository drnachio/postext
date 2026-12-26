#!/usr/bin/env python3
"""Compare two files of document trees, field by field.

    compare.py REFERENCE NATIVE [PATH] [--rows N]

A line of each file is {"key", "tree"}. The report counts, for each field,
the places where it differs, is missing or is only in the second file, with
the first case. PATH shows the first differences under one field.

What the two engines may write in their own way is settled first: the names
of the blocks, and where a word of one look is cut in pieces.
"""
import collections, json, re, sys

# What the composer of 1.x writes for itself. No reader of a tree uses it.
COMPOSER = {'bandCapped', 'trailingCap', 'runtFix', 'balancing', 'snappedToGrid', 'dirty', 'iterationCount',
            'gridRefused', 'headFloatFoot', 'forcedBreak', 'regainsGrid', 'headingNumber', 'innerRect', 'childIds', 'wordOverflow',
            'statementEdges', 'unprinted', 'justifiedSpaceLimitRatio', 'layoutKey', 'exclusions', 'lineNumberMarks', 'lastLineNumber', 'lineNumberRestarted',
            'titleBreaks', 'titleLength'}
# Numbers that only say which parts belong together.
GROUPS = {'contentIndex', 'containerId', 'calloutPath'}
FACES = ('boldFontString', 'italicFontString', 'boldItalicFontString', 'boldColor', 'italicColor', 'refColor')
NAMED = {'id', 'ownerId', 'blockId', 'childIds'}
NUMBER = r'-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?'
DRAWN = re.compile(f'(?:{NUMBER}|[A-Za-z]|[\\s,])+')
FONT = re.compile(r'(\d+\.\d+|\d+)px')


# The number of a passage in its block.
PASSAGES = {'charStyle'}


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
            f = lambda s: FONT.sub(lambda m: f'{float(m[1]):.3f}px', s).replace('400 ', '')
            return f(a) == f(b)
    if isinstance(a, str) and isinstance(b, str) and a[:1] == b[:1] == 'M' and DRAWN.fullmatch(a) and DRAWN.fullmatch(b):
        # The path of a drawing, with its numbers written in full or not.
        parts = [re.findall(NUMBER + '|[A-Za-z]', s) for s in (a, b)]
        same = lambda x, y: x == y or not x.isalpha() and not y.isalpha() and near(float(x), float(y))
        return len(parts[0]) == len(parts[1]) and all(map(same, *parts))
    return a == b


def join(parts, order):
    """Pieces of a word that look the same are one piece, with the order in
    which the pieces are painted."""
    out, homes = [], []
    for p in parts:
        look = {k: v for k, v in p.items() if k not in ('text', 'width', 'sourceText')}
        if out and p['kind'] in ('text', 'space') and set(look) <= PLAIN and look == out[-1][0]:
            if 'sourceText' in p or 'sourceText' in out[-1][1]:
                out[-1][1]['sourceText'] = out[-1][1].get('sourceText', out[-1][1]['text']) + p.get('sourceText', p['text'])
            out[-1][1]['text'] += p['text']
            out[-1][1]['width'] += p['width']
        else:
            out.append((look, dict(p)))
        homes.append(len(out) - 1)
    order = list(dict.fromkeys(homes[i] for i in order or () if i < len(homes)))
    return [p for _, p in out], order if order != sorted(order) else None


PLAIN = {'kind', 'bold', 'italic', 'href', 'fontString', 'color', 'level', 'rtl', 'tracking', 'charStyle',
         'refResourceId', 'lang', 'script', 'baselineShift', 'inserted', 'refAnchor', 'refPageIndex', 'pageLink'}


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
        if s['kind'] == 'space' and 'leader' not in s:
            return {k: x for k, x in s.items() if k not in ('bold', 'italic', 'color', 'fontString')}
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
        r = d['bbox']
        return r['x'], r['y'], r['x'] + r['width'], r['y'] + r['height']
    def shaped(d):
        box = d.get('box', {})
        return d['kind'] == 'path' and 'elementId' not in d or 'borderRadiiPx' in box or 'borderSides' in box or d['kind'] == 'box' and 'clip' in d
    out, held = [], []
    for d in blocks:
        if d['kind'] == 'box' and not d.get('box', {}).get('borderWidthPx') and 'elementId' not in d and held:
            pass
        elif not shaped(d):
            out.append(d)
            continue
        a = area(d)
        if any(a[0] >= h[0] - 1 and a[1] >= h[1] - 1 and a[2] <= h[2] + 1 and a[3] <= h[3] + 1 for h in held):
            continue
        held.append(a)
        out.append({'kind': 'surface', 'bbox': d['bbox']})
    return out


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


def settle(v):
    if isinstance(v, list):
        return [settle(x) for x in v]
    if not isinstance(v, dict):
        return v
    out = {}
    if 'frames' in (v.get('composed') or {}):
        v = framed(v)
    if v.get('paragraphStyleId', '').startswith('__postext-ex'):
        v = {**{k: x for k, x in v.items() if k != 'paragraphStyleId'}, 'ex': True}
    if v.get('callout', {}).get('styleId', '').startswith('__postext-ex'):
        # A drawn part is found by its place. Its words and lines have no name.
        style = re.sub(r'-(match|grid|area)-\d+(-t\d+)?$', r'-\1', v['callout']['styleId'])
        bare = lambda d: {k: x for k, x in d.items() if k not in ('elementId', 'sourceStart', 'sourceEnd', 'sourceText', 'sourceMap', 'sourcePrefixLen')}
        over = {**v['designOverlay'], 'blocks': [{**bare(d), **({'clip': False} if d['kind'] == 'text' else {})} for d in v['designOverlay']['blocks']]}
        v = {**v, 'ex': True, 'callout': {**v['callout'], 'styleId': style}, 'designOverlay': over}
    if 'bulletChip' in v:
        v = {k: x for k, x in v.items() if k != 'bulletColor'}  # The label has its own.
    if 'glossEntry' in v:
        # Its numbers lead to their pages only in Rust.
        lines = [{**l, 'segments': [{k: x for k, x in s.items() if k != 'pageLink'} for s in l['segments']]} for l in v['lines']]
        v = {**v, 'lines': lines}
    if 'lines' in v and 'textAlign' in v:
        v = painted(v)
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
        if k in ('textAlign', 'fontString', 'color') and v.get('type') in ('resource', 'callout'):
            continue  # It has no lines.
        if k in ('contentWarnings', 'configWarnings'):
            kinds = collections.defaultdict(list)
            for w in x:
                kinds[w['kind']].append(w)
            rank = lambda w: (w.get('sourceStart', -1), w.get('pageIndex', -1), sorted((i, rounded(y)) for i, y in w.items()))
            x = {n: sorted(w, key=rank) for n, w in kinds.items()}
        if k == 'callout':
            x = {i: y for i, y in x.items() if i in ('styleId', 'part', 'continued')}
        if k == 'designOverlay':
            x = {**x, 'blocks': sorted(map(worded, surfaces(x['blocks'])), key=place)}
        if k == 'runs' and len({(FONT.sub('', r['fontString']), r.get('color')) for r in x}) == 1 and 'baselineY' in v:
            continue  # A design line in one face.
        if k == 'floats' and 'composed' not in v:
            x = grouped(x)
        if k == 'svg' and ('viewBox' in v or 'items' in v):
            continue  # The markup of a drawing. Its paths are compared.
        if k == 'warnings' and 'minTextPx' in v:
            continue  # They are among the findings of the book.
        if k in ('header', 'footer'):
            # A running text without words paints nothing.
            seen = [b for b in x['blocks'] if b['kind'] != 'text' or 'box' in b or any(r['text'] for r in b['lines'])]
            if not seen:
                continue
            x = {**x, 'blocks': seen}
        if k == 'order':
            continue  # Settled with the segments.
        if k == 'segments':
            x, found = passages(x)
            x, order = join(x, v.get('order'))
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
                bare = lambda d: {**d, 'sourceMap': d['sourceMap'][:1], 'lines': [{k: x for k, x in l.items() if k not in places} for l in d['lines']]}
                a, b = bare(a), bare(b)
            if a.get('converged') is False:
                a = {**a, 'converged': b.get('converged')}  # 1.x gives up after some passes.
            asked = {'glyphFallback', 'glyphFallbackAt'}
            if asked & set(b.get('contentWarnings', ())) and not asked & set(a.get('contentWarnings', ())):
                # The reference has no way to ask a font for its letters.
                rest = {k: x for k, x in b['contentWarnings'].items() if k not in asked}
                b = {**{k: x for k, x in b.items() if k != 'contentWarnings'}, **({'contentWarnings': rest} if rest else {})}
            if 'startRow' in a and not a.get('continued') and not b.get('continued'):
                a = {**a, 'startRow': b.get('startRow')}  # Before or after the header.
            if 'attrSources' in b and 'attrSources' not in a:
                # 1.x writes them on some of the titles.
                b = {k: x for k, x in b.items() if k != 'attrSources'}
            if a.get('ex') and 'lines' in a and 'lines' in b:
                # The parts of an exercise. 1.x places them where the exercise
                # opens, and Rust where their words are.
                a, b = ({k: x for k, x in d.items() if k not in ('ex', 'sourceStart', 'sourceEnd', 'sourceMap')} for d in (a, b))
                bare = lambda ls: [{k: x for k, x in l.items() if k not in ('sourceStart', 'sourceEnd')} for l in ls]
                a, b = {**a, 'lines': bare(a['lines'])}, {**b, 'lines': bare(b['lines'])}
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


main()
