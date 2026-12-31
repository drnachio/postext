#!/usr/bin/env python3
"""Compare the documents of the native engine with those of 1.x.

    diff.py REF.jsonl.gz NEW.jsonl.gz KNOWN.json OUT.json
    diff.py --check REF.jsonl.gz      alter a document in each way: every one must be found

The pages have the rules of ../tree/compare.py and ../random/run.py. The rest,
which those rules leave out, has to be the same: the settings, `blocks`, the
three lists of warnings, what the paginator keeps, and MEMBERS.
"""
import collections, copy, fnmatch, gzip, json, pathlib, re, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'random'))
import run

near = run.rules['near']
WARNINGS = ('warnings', 'contentWarnings', 'configWarnings')
# Members of the document that the rules of the pages leave out, and the Sandbox reads.
MEMBERS = ('iterationCount', 'converged', 'lastLineNumber', 'lineNumberRestarted', 'gridBalancing')
# Only these may be listed in known.json: a page, a line, a record or a warning never.
LISTED = re.compile(r'iterationCount$|\.(x|y|width|height)$')
ASPECTS = ('pages', 'lines', 'look', 'tree', 'warnings', 'config', 'blocks', 'record', 'members')


def walk(a, b, path, exact=True):
    """Each place where two values differ. Without `exact`, numbers may be 0.01 apart."""
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted({*a, *b}):
            if k not in b or k not in a:
                yield f'{path}.{k}', 'extra' if k in b else 'missing', a.get(k), b.get(k)
            else:
                yield from walk(a[k], b[k], f'{path}.{k}', exact)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            yield path, 'length', len(a), len(b)
        for x, y in zip(a, b):
            yield from walk(x, y, path + '[]', exact)
    elif a != b if exact or isinstance(a, bool) or isinstance(b, bool) else not near(a, b):
        yield path, 'differs', a, b


def warnings(a, b):
    """The warnings that only one of the documents has, in any order."""
    for name in WARNINGS:
        left = list(b.get(name) or ())
        for w in a.get(name) or ():
            found = next((i for i, v in enumerate(left) if not any(walk(w, v, '', False))), None)
            if found is None:
                yield f'{name}.{w["kind"]}', 'missing', w, None
            else:
                del left[found]
        for v in left:
            yield f'{name}.{v["kind"]}', 'extra', None, v


def notes_last(row):
    """`blocks` with the footnotes at the end. 1.x puts them there, or after
    their page when the page comes from the pass before."""
    names = {f'{p} float {b["type"]} {((b.get("lines") or [{}])[0].get("text") or "").strip()}'
             for p, page in enumerate(row['tree']['pages']) for b in page.get('floats') or () if 'footnoteNote' in b}
    note = lambda place: place.removesuffix(', not as in the page') in names
    return sorted(row['blocks'], key=note)


def verdict(a, b, configs, known):
    """`a` and `b` are rows of the two files. `configs`: the settings of each, by name."""
    row = {'key': a['key'], 'pages': [len(a['tree']['pages']), None]}
    if 'reason' in b:
        listed = [i for i, k in enumerate(known['fallbacks']) if fnmatch.fnmatch(a['key'], k['builds']) and re.search(k['reason'], b['reason'])]
        kind = 'stopped' if b['reason'].startswith('stopped') else 'fallback' if listed else 'refused'
        return {**row, 'verdict': kind, 'reason': b['reason'], 'used': [f'fallbacks/{i}' for i in listed]}
    x, y = a['tree'], b['tree']
    a, b = {**a, 'blocks': notes_last(a)}, {**b, 'blocks': notes_last(b)}
    row['pages'][1] = len(y['pages'])
    found = [('config' + p, *rest) for p, *rest in walk(configs[0][a['config']], configs[1][b['config']], '')] if a['config'] != b['config'] else []
    found += [('record' + p, *rest) for p, *rest in walk(a['record'], b['record'], '')]
    first = next((i for i, (m, n) in enumerate(zip(a['blocks'], b['blocks'])) if m != n), None)
    if a['blocks'] != b['blocks']:
        found.append(('blocks', 'length' if len(a['blocks']) != len(b['blocks']) else 'differs',
                      f'{len(a["blocks"])}: {a["blocks"][first] if first is not None else "…"}', f'{len(b["blocks"])}: {b["blocks"][first] if first is not None else "…"}'))
    seen = list(warnings(x, y))
    members = [m for k in MEMBERS for m in walk({k: x[k]} if k in x else {}, {k: y[k]} if k in y else {}, '')]
    same = run.same_lines(x, y)
    tree, painted = run.differences(x, y, a['key'])
    bad = {'pages': row['pages'][0] != row['pages'][1], 'lines': not same, 'look': painted or not same, 'tree': bool(tree), 'warnings': bool(seen),
           'config': any(f[0].startswith('config') for f in found), 'blocks': a['blocks'] != b['blocks'],
           'record': any(f[0].startswith('record') for f in found), 'members': bool(members)}
    # The rules of the pages read the warnings too, less strictly.
    found += seen + [(p[1:], *rest) for p, *rest in members] + [f for f in tree if not re.match(r'\.\w*[wW]arnings\b', f[0])]
    used, left = set(), []
    for f in found:
        i = next((i for i, k in enumerate(known['differences']) if f[1] == 'differs' and f[0] in k['fields'] and fnmatch.fnmatch(a['key'], k['builds'])), None)
        if i is None or bad['pages'] or bad['lines'] and f[0] != 'iterationCount':
            left.append(f)
        else:
            used.add(f'differences/{i}')
    fields = collections.Counter(f'{p} {how}' for p, how, *_ in left)
    firsts = {}
    for p, how, m, n in left:
        firsts.setdefault(f'{p} {how}', [cut(m), cut(n)])
    # The release audit verifies each engine label against the original
    # streams. Keep that evidence even if e.g. a moved side figure has
    # already produced forty more frequent kinds of differences.
    shown = fields.most_common(40)
    shown.extend((f, n) for f, n in fields.items() if f.startswith('record.engine ') and (f, n) not in shown)
    return {**row, 'verdict': 'different' if left else 'listed' if used else 'equal', 'bad': [k for k in ASPECTS if bad[k]], 'used': sorted(used),
            'fields': [[f, n, *firsts[f]] for f, n in shown]}


def cut(v):
    text = v if isinstance(v, str) else json.dumps(v, ensure_ascii=False)
    return text[:240]


def read(path):
    """The rows of a file, and the settings that they name."""
    configs = {}
    def rows():
        with gzip.open(path, 'rt', encoding='utf-8') as file:
            for line in file:
                row = json.loads(line)
                if 'value' in row:
                    configs[row['config']] = row['value']
                else:
                    yield row
    return rows(), configs


def load(path):
    known = json.loads(pathlib.Path(path).read_text(encoding='utf-8'))
    for k in known['differences']:
        wrong = [f for f in k['fields'] if not LISTED.search(f) or re.match(r'config|record|blocks|\w*[wW]arnings', f)]
        if wrong or not k.get('why'):
            sys.exit(f'{path}: {k["builds"]} lists {wrong or "a difference without its cause"}')
    if any(not k.get('why') for k in known['fallbacks']):
        sys.exit(f'{path}: a fallback without its cause')
    return known


def check(path):
    rows, configs = read(path)
    rows = [r for r in rows if len(r['tree']['pages']) > 1 and r['record'] and r['tree'].get('contentWarnings')]
    if not rows:
        sys.exit(f'{path}: no build to alter')
    whole = rows[0]
    line = lambda t: next(b for p in t['pages'] for c in p['columns'] for b in c['blocks'] if b['type'] == 'paragraph')['lines'][0]
    moved = next(iter(configs[whole['config']]))
    changes = {
        'nothing': (lambda r, c: None, set()),
        'a page less': (lambda r, c: r['tree']['pages'].pop(), {'pages', 'lines', 'look', 'tree'}),
        'a word': (lambda r, c: line(r['tree']).update(text='other'), {'lines', 'look', 'tree'}),
        'a line lower': (lambda r, c: line(r['tree'])['bbox'].update(y=line(r['tree'])['bbox']['y'] + 9), {'lines', 'look', 'tree'}),
        'a width': (lambda r, c: line(r['tree'])['bbox'].update(width=line(r['tree'])['bbox']['width'] + .3), {'tree'}),
        'a warning less': (lambda r, c: r['tree']['contentWarnings'].pop(), {'tree', 'warnings'}),
        'a warning more': (lambda r, c: r['tree'].update(warnings=[{'kind': 'calloutOverflow'}]), {'tree', 'warnings'}),
        'a setting': (lambda r, c: (c.update(other={**c[r['config']], moved: 'other'}), r.update(config='other')), {'config'}),
        'the order of the blocks': (lambda r, c: r['blocks'].reverse(), {'blocks'}),
        'the record': (lambda r, c: r['record'].update(pageCount=99), {'record'}),
        'changed engine outside the first 40': (
            lambda r, c: r['record'].update({f'added{i}': i for i in range(45)}, engine='changed'), {'record'}),
        'the last line number': (lambda r, c: r['tree'].update(lastLineNumber=7), {'members'}),
    }
    listed = {'fallbacks': [], 'differences': [{'builds': '*', 'fields': ['iterationCount', '.pages[].columns[].blocks[].lines[].bbox.width', '.pages[].columns[].blocks[].lines[].bbox.y']}]}
    failed = 0
    for name, (change, wanted) in changes.items():
        a, b, other = copy.deepcopy(whole), copy.deepcopy(whole), dict(configs)
        change(b, other)
        row = verdict(a, b, (configs, other), listed)
        end = 'equal' if name == 'nothing' else 'listed' if name == 'a width' else 'different'
        missing_engine = name == 'changed engine outside the first 40' and not any(
            field == 'record.engine differs' and count == 1 and new == 'changed'
            for field, count, _, new in row['fields'])
        if set(row['bad']) != wanted or row['verdict'] != end or missing_engine:
            failed += 1
            print(f'{name}: missing engine difference' if missing_engine else
                  f'{name}: {row["verdict"]} {row["bad"]}, not {end} {sorted(wanted)}')
    print(len(changes) - failed, 'of', len(changes), 'changes are found as they should')
    return failed > 0


def main():
    if sys.argv[1:2] == ['--check'] and len(sys.argv) == 3:
        return check(sys.argv[2])
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    known = load(sys.argv[3])
    (ones, old), (twos, new) = read(sys.argv[1]), read(sys.argv[2])
    out, b = [], next(twos, None)
    for a in ones:
        # The second file has some of the builds of the first, in the same order.
        if b is None or a['key'] != b['key']:
            continue
        out.append(verdict(a, b, (old, new), known))
        b = next(twos, None)
    if b is not None:
        sys.exit(f'{b["key"]} was not recorded')
    pathlib.Path(sys.argv[4]).write_text(json.dumps(out, ensure_ascii=False), encoding='utf-8')


if __name__ == '__main__':
    sys.exit(main())
