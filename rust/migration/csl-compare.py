"""Compare every public citation result and optionally its independent Markdown inputs.

The sources subcommand exports only a list of relative Markdown filenames
and the requested style and rendering options for each cookbook selection.
The differences subcommand reads the letters and their formatting, whatever
the tags are, counts what differs and shows a sample of every style.
"""
from argparse import ArgumentParser
from collections import Counter
from html import unescape
import itertools
import json
from pathlib import Path
import re
import sys


def load(path):
    with path.open(encoding='utf-8') as stream:
        for line in stream:
            yield json.loads(line)


def sources(path):
    for row in load(path):
        record = {
            'name': row['name'],
            'sources': row['sources'],
            'options': {k: v for k, v in row['options'].items() if k != 'items'},
        }
        print(json.dumps(record, ensure_ascii=False))


def compare(expected, actual, markdown):
    cases = refs = cites = entries = 0
    for a, b in itertools.zip_longest(load(expected), load(actual)):
        if a is None or b is None or a['name'] != b['name']:
            raise SystemExit(f'Case sequence differs at record {cases}')
        if 'error' in b:
            raise SystemExit(f"{a['name']} failed with {b['error']}")
        pairs = [('result', a['result'], b['result'])]
        if markdown:
            for k, v in [('items', a['options']['items']), ('clusters', a['clusters']), ('ids', a['ids'])]:
                pairs.append((k, v, b['inputs'][k]))
            refs += len(a['options']['items'])
        for key, left, right in pairs:
            if left != right:
                print(json.dumps(dict(name=a['name'], field=key, expected=left, actual=right),
                                 ensure_ascii=False), file=sys.stderr)
                raise SystemExit(1)
        cases += 1
        cites += len(a['result']['citations'])
        entries += len(a['result']['bibliography']['entries'])
    if not cases:
        raise SystemExit('Empty citation control')
    print(f'{cases} matching cases, {cites} citations, {entries} entries'
          + (f', {refs} independently parsed records' if markdown else ''))


def runs(markup):
    """The text with the formatting of each stretch, as [text, format, href]."""
    out = []
    stack = [frozenset()]
    # The engine that reads 1.x entries leaves the borders of blocks in them.
    markup = re.sub(r'\s*</div>\s*<div[^>]*>\s*', ' ', markup)
    for tag, text in re.findall(r'(<[^>]*>)|([^<]+|<)', markup):
        if text:
            text = unescape(text)
            if out and out[-1][1] == stack[-1]:
                out[-1][0] += text
            else:
                out.append([text, stack[-1]])
            continue
        name = re.match(r'</?(\w*)', tag)[1]
        if tag.startswith('</'):
            if len(stack) > 1:
                stack.pop()
            continue
        now = set(stack[-1])
        style = re.search(r'style="([^"]*)"', tag)
        for key, value in re.findall(r'([\w-]+):\s*([\w-]+)', style[1] if style else ''):
            now = {v for v in now if not v.startswith(key)}
            if value not in ('normal', 'none', 'baseline'):
                now.add(f'{key}:{value}')
        plain = {'i': 'font-style:italic', 'b': 'font-weight:bold', 'u': 'text-decoration:underline'}
        if name in plain:
            now.add(plain[name])
        elif name in ('sup', 'sub'):
            now.add(name)
        elif name == 'a':
            now.add('href:' + unescape(re.search(r'href="([^"]*)"', tag)[1]))
        stack.append(frozenset(now))
    return out


def shown(markup):
    out = ''
    for text, style in runs(markup):
        marks = ','.join(sorted(v.split(':', 1)[-1] for v in style))
        out += f'{{{marks}|{text}}}' if marks else text
    return out


def differences(expected, actual, only, limit):
    total, wrong, by = Counter(), Counter(), Counter()
    sample = Counter()
    for a, b in itertools.zip_longest(load(expected), load(actual)):
        if a is None or b is None or a['name'] != b['name']:
            raise SystemExit('Case sequence differs')
        if 'failed' in a['result']:
            total['failed in 1.x'] += 1
            continue
        kind, style = (a['name'].split('/') + [''])[:2]
        if only and only not in a['name']:
            continue
        pairs = []
        left, right = a['result'], b.get('result')
        if right is None:
            pairs = [('error', '', b['error'])]
        else:
            for i, (x, y) in enumerate(zip(left['citations'], right['citations'])):
                pairs.append(('citation', shown(x), shown(y), a['clusters'][i]))
            x, y = left['bibliography'], right['bibliography']
            pairs.append(('order', [e['id'] for e in x['entries']], [e['id'] for e in y['entries']]))
            pairs.append(('list', {k: v for k, v in x.items() if k != 'entries'},
                          {k: v for k, v in y.items() if k != 'entries'}))
            other = {e['id']: e for e in y['entries']}
            for e in x['entries']:
                f = other.get(e['id'], {})
                pairs.append(('entry', shown(e['html']), shown(f.get('html', '')), e['id']))
                pairs.append(('label', shown(e.get('label', '')), shown(f.get('label', '')), e['id']))
            for key in ('kind', 'numeric', 'terms', 'numbers'):
                pairs.append((key, left[key], right[key]))
        bad = False
        for what, x, y, *about in pairs:
            total[what] += 1
            if x == y:
                continue
            bad = True
            wrong[what] += 1
            by[kind, what] += 1
            by[style, what] += 1
            sample[style, kind] += 1
            if limit and sample[style, kind] <= limit:
                print(f"{a['name']} {what} {json.dumps(about, ensure_ascii=False)}\n  1.x    {x}\n  native {y}")
        total['cases'] += 1
        wrong['cases'] += bad
    print(json.dumps({'compared': total, 'different': wrong}, ensure_ascii=False))
    for (name, what), n in by.most_common():
        print(f'{n:6} {name} {what}')
    return sum(wrong.values())


def suite(expected, actual, limit):
    """Count what 1.x and the native processor say of the public CSL tests.

    The result of a test has the words and their formatting. 1.x sets some
    no-break spaces of its own, so against the suite a space is a space."""
    def loose(text):
        return re.sub(r'\s+', ' ', re.sub(r'<div class="csl-(?:left-margin|right-inline|indent|block)">', ' ', text)).strip()

    count, sample = Counter(), Counter()
    for a, b in itertools.zip_longest(load(expected), load(actual)):
        if a is None or b is None or a['name'] != b['name']:
            raise SystemExit('Case sequence differs')
        mode = a['name'].split('/')[0]
        sides = []
        for result in (a['result'], b.get('result') or {}):
            if mode == 'citation':
                sides.append(result.get('citations', [str(result) + str(b.get('error'))]))
            else:
                sides.append([e['html'] for e in result.get('bibliography', {}).get('entries', [])])
        wanted = a['expected']
        numbered = re.findall(r'^(?:>>|\.\.)\[(\d+)\] (.*)$', wanted, re.M)
        if mode == 'bibliography':
            wanted = [v for v in re.split(r'<div class="csl-entry">', wanted)[1:]]
        elif numbered:
            wanted = [v for _, v in numbered]
            sides = [[side[int(i)] if int(i) < len(side) else '' for i, _ in numbered] for side in sides]
        else:
            wanted = wanted.split('\n')
        look = lambda side: [re.sub(r'\s+', ' ', shown(loose(v))).strip() for v in side]
        old, new = (look(side) == look(wanted) for side in sides)
        same = [shown(v) for v in sides[0]] == [shown(v) for v in sides[1]]
        count['cases'] += 1
        count['as the suite, 1.x'] += old
        count['as the suite, native'] += new
        count['as the suite, only 1.x'] += old and not new
        count['as the suite, only native'] += new and not old
        count['native as 1.x'] += same
        if not same:
            sample[(old, new)] += 1
            if sample[(old, new)] <= limit:
                print(f"{a['name']} (1.x {old}, native {new})\n  suite  {wanted}\n  1.x    {sides[0]}\n  native {sides[1]}")
    print(json.dumps(count, ensure_ascii=False))


if __name__ == '__main__':
    args = ArgumentParser(description=__doc__)
    sub = args.add_subparsers(dest='operation', required=True)
    sub.add_parser('sources').add_argument('host', type=Path)
    check = sub.add_parser('compare')
    check.add_argument('host', type=Path)
    check.add_argument('native', type=Path)
    check.add_argument('--markdown', action='store_true')
    check = sub.add_parser('differences')
    check.add_argument('host', type=Path)
    check.add_argument('native', type=Path)
    check.add_argument('--only', default='', help='part of the names of the cases')
    check.add_argument('--show', type=int, default=0, help='cases to show of each style and kind')
    check = sub.add_parser('suite')
    check.add_argument('host', type=Path)
    check.add_argument('native', type=Path)
    check.add_argument('--show', type=int, default=0, help='cases to show of each outcome')
    spec = args.parse_args()
    if spec.operation == 'sources':
        sources(spec.host)
    elif spec.operation == 'differences':
        sys.exit(1 if differences(spec.host, spec.native, spec.only, spec.show) else 0)
    elif spec.operation == 'suite':
        suite(spec.host, spec.native, spec.show)
    else:
        compare(spec.host, spec.native, spec.markdown)
