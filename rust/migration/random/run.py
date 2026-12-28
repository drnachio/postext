#!/usr/bin/env python3
"""Set documents made at random with 1.x and with the native engine, and
count the trees that are equal.

    run.py [KIND ...] [--count 100] [--seed 1] [--work DIR] [--out DIR] [--edits N [--wide]]

DIR of `--work` takes the cases and both trees, and that of `--out` one report
for each kind. NATIVE names the example `document_tree`, and README.md the
other variables. With `--edits` the native engine edits each case N times
instead, and compares the result with a new composition. `--wide` also moves,
repeats and removes passages and blocks, changes fences and attributes, and
takes edits back, in every chapter.
"""
import argparse, collections, json, os, pathlib, re, subprocess, sys, tempfile, time
import documents

HERE = pathlib.Path(__file__).resolve().parent
TREE = HERE.parent / 'tree'
NATIVE = pathlib.Path(os.environ.get('NATIVE') or HERE.parents[1] / 'target/release/examples/document_tree').resolve()

# Under this name compare.py does not run as a command.
rules = {'__name__': 'compare'}
exec(compile((TREE / 'compare.py').read_text(), 'compare.py', 'exec'), rules)


# What a page shows besides its lines and objects: running heads, notes,
# designs, tables, line numbers, lines and bands under words, and the look of letters.
PAINTED = re.compile(r'\.((header|footer)\.blocks|footnoteAreas|lineNumbers|openerBand|designOverlay|captionLines|cells|tab|marks|'
                     r'highlights|runs|chip|fontString|color|kashida|baseline)\b')
RECORDED = re.compile(r'\.source\w+$|Warnings|\.log\b|\.footnoteAreas\[\]\.bbox\.height$')


class First(rules['Report']):
    """The differences between two trees, in the order of the tree."""

    def __init__(self):
        super().__init__(None)
        self.found, self.painted = [], False

    def add(self, path, how, a, b, key):
        self.found.append((path, how, str(a)[:80], str(b)[:80]))
        small = isinstance(a, (int, float)) and isinstance(b, (int, float)) and abs(a - b) < .6
        self.painted |= bool(PAINTED.search(path)) and not RECORDED.search(path) and not small


def differences(a, b, key):
    """Each difference, and whether one of them is of something PAINTED."""
    a.pop('blocks', None)
    report = First()
    rules['names'].clear()
    a = rules['settle'](a)
    rules['names'].clear()
    report.walk(a, rules['settle'](b), '', key)
    return report.found, report.painted


def lines(tree):
    """Each line of the text and each object with its page and its place."""
    out = []
    for page in tree['pages']:
        blocks = [b for c in page['columns'] for b in c['blocks']] + page.get('floats', [])
        for f in (page.get('composed') or {}).get('frames', []):
            blocks += f.get('facingBlocks', [])
        for b in blocks:
            rows = [(l['bbox'], l['text'].strip()) for l in b.get('lines', ()) if l.get('text', '').strip()]
            rows += [(b['bbox'], '')] if b['type'] in ('resource', 'mathDisplay') else []
            out += [(page['index'], text, r['x'], r['y'], r['width']) for r, text in rows]
    return sorted(out, key=lambda r: (*r[:2], round(r[3]), round(r[2])))


def same_lines(a, b):
    a, b = lines(a), lines(b)
    near = lambda x, y: x[:2] == y[:2] and all(abs(m - n) < .6 for m, n in zip(x[2:], y[2:]))
    return len(a) == len(b) and all(map(near, a, b))


def trees(command, cases, folder, limit):
    """The lines that a command writes. A command that stops, or that writes
    nothing for `limit` seconds, is started again after the case at fault."""
    out, rows = folder / 'part.out', []
    given, log = folder / 'part.jsonl', folder / 'part.log'
    while len(rows) < len(cases):
        given.write_text(''.join(cases[len(rows):]), encoding='utf-8')
        out.write_text('')
        with open(log, 'w') as errors:
            run = subprocess.Popen([*command, given, out], cwd=TREE, stdout=errors, stderr=errors)
            size, since, error = 0, time.monotonic(), None
            while run.poll() is None and not error:
                time.sleep(.1)
                if out.stat().st_size != size:
                    size, since = out.stat().st_size, time.monotonic()
                elif time.monotonic() - since > limit:
                    run.kill()
                    error = 'does not end'
            run.wait()
        # The last line of a command that stopped may be cut.
        rows += out.read_text(encoding='utf-8', errors='replace').split('\n')[:-1]
        if len(rows) < len(cases):
            found = re.search(r'panicked.*|\w*Error.*', log.read_text())
            # The native example keeps some lines back, and says no name.
            if run.returncode != 0 and command[0] == NATIVE and len(cases) - len(rows) > 1:
                rows += trees(command, cases[len(rows):len(rows) + 1], folder, limit)
                continue
            key = json.loads(cases[len(rows)])['key']
            rows.append(json.dumps({'key': key, 'tree': None, 'error': error or (found[0][:200] if found else 'stopped')}))
    return rows


def compare(kind, cases, reference, native):
    counts = collections.Counter(cases=len(cases), equal=0, sameLook=0, different=0, refused=0)
    groups = {}
    for case, a, b in zip(cases, reference, native, strict=True):
        case, a, b = json.loads(case), json.loads(a), json.loads(b)
        assert case['key'] == a['key'] == b['key'], (case['key'], a['key'], b['key'])
        if a['tree'] is None and b['tree'] is None:
            counts['refused'] += 1
            continue
        if a['tree'] is None or b['tree'] is None:
            side = '1.x' if a['tree'] is None else 'native'
            found, seen = [(f'{side} gives no tree', 'error', str(a.get('error')), str(b.get('error')))], False
        else:
            found, painted = differences(a['tree'], b['tree'], case['key'])
            seen = bool(found) and not painted and same_lines(a['tree'], b['tree'])
        if not found:
            counts['equal'] += 1
            continue
        counts['sameLook' if seen else 'different'] += 1
        path, how, x, y = found[0]
        name = f'{path} {how}'.strip()
        row = groups.setdefault(name, {'first': name, 'count': 0, 'different': 0, 'cases': [], '1.x': x, 'native': y})
        row['count'] += 1
        row['different'] += not seen
        row['cases'].append(int(case['key'].rsplit('/')[-1]))
    return {**counts, 'groups': sorted(groups.values(), key=lambda g: (-g['count'], g['first']))}


def edited(kind, cases, folder, count, wide):
    given, out = folder / f'{kind}.jsonl', folder / f'{kind}.edits'
    done = subprocess.run([NATIVE, given, out], capture_output=True, text=True,
                          env={**os.environ, 'EDITS': str(count), **({'WIDE': '1'} if wide else {})})
    if done.returncode:
        sys.exit(f'{kind}: {done.stderr[:400]}')
    rows = done.stdout.splitlines()
    wrong = [r[:200] for r in rows if re.search(r' edit \d+ in \d+ at ', r)]
    pages = [r.split() for r in rows if ' kept ' in r and r not in wrong]
    return {'cases': len(cases), 'edited': len(pages), 'editsOfEach': count, 'keptPages': sum(int(r[-3]) for r in pages),
            'pages': sum(int(r[-1]) for r in pages), 'wrong': wrong}


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('kinds', nargs='*', metavar='KIND')
    ask.add_argument('--count', type=int, default=100)
    ask.add_argument('--seed', type=int, default=1)
    ask.add_argument('--limit', type=int, default=30, help='seconds that one document may take')
    ask.add_argument('--work', type=pathlib.Path)
    ask.add_argument('--out', type=pathlib.Path)
    ask.add_argument('--edits', type=int)
    ask.add_argument('--wide', action='store_true')
    asked = ask.parse_args()
    unknown = set(asked.kinds) - set(documents.KINDS)
    if unknown:
        sys.exit(f'no such kind: {", ".join(sorted(unknown))}')
    work = (asked.work or pathlib.Path(tempfile.mkdtemp())).resolve()
    for folder in filter(None, (work, asked.out)):
        folder.mkdir(parents=True, exist_ok=True)
    for kind in asked.kinds or documents.KINDS:
        cases = [json.dumps(documents.case(kind, asked.seed, n), ensure_ascii=False) + '\n' for n in range(asked.count)]
        (work / f'{kind}.jsonl').write_text(''.join(cases), encoding='utf-8')
        if asked.edits:
            report = edited(kind, cases, work, asked.edits, asked.wide)
            print(f'{kind:15}', *(f'{k} {len(v) if k == "wrong" else v}' for k, v in report.items()), flush=True)
        else:
            both = []
            for name, command in (('ref', ['node', 'reference.mjs']), ('new', [NATIVE])):
                both.append(trees(command, cases, work, asked.limit))
                (work / f'{kind}.{name}').write_text('\n'.join(both[-1]) + '\n', encoding='utf-8')
            report = compare(kind, cases, *both)
            print(f'{kind:15}', *(f'{k} {v}' for k, v in report.items() if k != 'groups'), flush=True)
            for g in report['groups'][:8]:
                print(f'  {g["count"]:4} {g["first"][:90]}  first {g["cases"][0]}: {g["1.x"][:30]} / {g["native"][:30]}', flush=True)
        if asked.out:
            name = f'{kind}-edits.json' if asked.edits else f'{kind}.json'
            text = json.dumps({'kind': kind, 'seed': asked.seed, **report}, ensure_ascii=False, indent=1)
            text = re.sub(r'\[[\d,\s]+\]', lambda m: re.sub(r'\s+', ' ', m[0]).replace('[ ', '[').replace(' ]', ']'), text)
            (asked.out / name).write_text(text + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
