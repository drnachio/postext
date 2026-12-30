#!/usr/bin/env python3
"""Check that a change of the native engine loses nothing against 1.x and
against the engine before the change.

    no-loss.py FIRST SECOND [--seeds 1 4 6 7 8] [--count 200] [--small 1000] [--grid 200] [--full]
               [--edits N] [--kinds KIND ...] [--trial THIRD] [--jobs N] [--work DIR] [--report FILE]

FIRST and SECOND are two builds of the example `document_tree`, before and
after the change. All kinds of documents.py, the small documents of small.py
and those of grids.py are set with 1.x and with both. The check fails when

- SECOND gives no tree where 1.x or FIRST gives one,
- a document that FIRST sets as 1.x does is not equal with SECOND,
- SECOND has more lines one over another, more lines off the sheet, more titles
  alone at the foot of a column or more pages than both 1.x and FIRST
  (more pages are no loss when 1.x and FIRST both have more of the other three
  than SECOND: they save the page with text over text, text off the sheet or a
  title alone),
- SECOND prints words over others or off the sheet as 1.x does, and FIRST does
  not,
- SECOND has other words than 1.x and FIRST, and than it has itself on a sheet
  three times as large, or
- an edit gives another tree than a new composition.

as-1x.patch gives the engine five faults of 1.x again. With a build of SECOND
that has them as THIRD, a document that differs, has more titles alone or has
more pages is no loss when THIRD does not lose it.

A document is no loss either, except for what it prints itself, where the pages
of 1.x show a fault: a figure for the whole page at the width of one column, a
figure in the text wider than its column, or words that both engines print once
and 1.x twice.

accepted-losses.json has the other cases that were studied, each with the
reason: a fault of 1.x, or a value that shows in no line.
With `--work` the trees of 1.x and what is known of FIRST are kept there for
another run. README.md names the variables that 1.x needs.
"""
import argparse, collections, concurrent.futures, contextlib, gzip, hashlib, json, os, pathlib, re, shutil, sys, tempfile

import documents, faults, grids, run

HERE = pathlib.Path(__file__).resolve().parent
CHUNK = 50
FEWER = ('overlaps', 'off the sheet', 'titles alone', 'pages')
# Every document has a tree with its words, and nothing is printed over
# anything, whatever 1.x does.
NEVER = ('no tree', 'other words', 'more overlaps', 'more off the sheet', 'wrong edit')


def digest(*parts):
    return hashlib.sha256('\n'.join(map(str, parts)).encode()).hexdigest()[:24]


def tools():
    """What decides about a tree. A change there makes the kept answers old."""
    files = (HERE / 'no-loss.py', HERE / 'faults.py', HERE / 'run.py', HERE.parent / 'tree/compare.py')
    return digest(*(file.read_text() for file in files))


def set_with(command, cases, folder, limit=60):
    run.NATIVE = command[0]
    part = pathlib.Path(tempfile.mkdtemp(dir=folder))
    # It sets a case alone when the native example stops.
    try:
        return run.trees(command, cases, part, limit)
    finally:
        shutil.rmtree(part)


class Known:
    """The trees of 1.x for some cases, and what is known of other trees."""

    def __init__(self, folder, cases, first):
        self.folder, self.cases, self.found = folder, cases, None
        text = ''.join(cases)
        self.trees, self.file = folder / 'reference.gz', folder / 'known.json'
        library = pathlib.Path(os.environ.get('POSTEXT_LETTER_DIST') or HERE.parents[2] / 'packages/postext/dist') / 'index.js'
        stamp = digest(text, (HERE.parent / 'tree/reference.mjs').read_text(), library.stat().st_mtime)
        with contextlib.suppress(OSError, ValueError):
            self.found = json.loads(self.file.read_text())
        if not self.found or self.found['cases'] != stamp or not self.trees.exists():
            # Some documents with holes keep 1.x going for ever.
            rows = set_with(['node', 'reference.mjs'], cases, folder, 12)
            self.trees.write_bytes(gzip.compress(('\n'.join(rows) + '\n').encode(), 6))
            self.found = {'cases': stamp}
        build = digest(first.stat().st_size, first.stat().st_mtime_ns, tools())
        self.rows = None
        if self.found.get('build') != build:
            self.found.update(build=build, answers=[{} for _ in cases])
            self.found['reference'] = [self.measure(json.loads(row)) for row in self.references()]
            rows = set_with([first], cases, folder)
            self.found['first'] = [self.answer(n, row) for n, row in enumerate(rows)]
            self.keep()

    def references(self):
        if self.rows is None:
            self.rows = gzip.decompress(self.trees.read_bytes()).decode().split('\n')[:-1]
        return self.rows

    def keep(self):
        self.file.write_text(json.dumps(self.found))

    @staticmethod
    def measure(row):
        tree = row['tree']
        return None if tree is None else {**faults.counts(tree), 'misprinted': faults.misprinted(tree)}

    def answer(self, n, row):
        """Whether a tree of case `n` is that of 1.x, the first difference and what it counts."""
        name = digest(row)
        known = self.found['answers'][n]
        if name not in known:
            new, old = json.loads(row), json.loads(self.references()[n])
            counts = self.measure(new)
            if None in (new['tree'], old['tree']):
                same, why = new['tree'] is old['tree'], str(new.get('error') or 'only native')[:200]
            else:
                found, _ = run.differences(old['tree'], new['tree'], new['key'])
                same, why = not found, ' '.join(map(str, found[0]))[:200] if found else ''
            known[name] = {'equal': same, 'why': why, 'counts': counts}
        return known[name]


def judge(reference, first, second):
    """What is wrong with the second tree of a document."""
    before, after = first['counts'], second['counts']
    if after is None:
        return [('no tree', second['why'])] if reference or before else []
    out = [('not equal any more', second['why'])] if first['equal'] and not second['equal'] else []
    if before and after['letters'] not in (before['letters'], (reference or before)['letters']):
        out.append(('other words', f"{after['letters']} letters, before {before['letters']}"))
    if not second['equal'] and reference and before:
        spared = any(after[name] < min(reference[name], before[name]) for name in FEWER[:3])
        for name in FEWER[:3] if spared else FEWER:
            if after[name] > max(reference[name], before[name]):
                out.append((f'more {name}', f'{after[name]}, 1.x {reference[name]}, before {before[name]}'))
    elif before:
        # 1.x never ends with some books. Nothing tells then which titles and pages are right.
        out += [(f'more {name}', f'{after[name]}, before {before[name]}') for name in FEWER[:2] if after[name] > before[name]]
    return out


def shown(reference, first, second):
    """The fault that the pages of 1.x show, if they show one."""
    letters = [tree['letters'] for tree in (reference, first['counts'], second['counts']) if tree]
    twice = len(letters) == 3 and letters[0] > letters[1] == letters[2]
    return 'words printed twice' if twice else reference['misprinted'] if reference else ''


def large(case):
    """The document on a sheet that divides next to nothing of it."""
    page = case['config'].get('page', {})
    sides = {side: {**page[side], 'value': page[side]['value'] * 3} for side in ('width', 'height') if side in page}
    return json.dumps({**case, 'config': {**case['config'], 'page': {**page, **sides}}}, ensure_ascii=False) + '\n'


def chunk(work, first, second, trial, edits, kind, seed, start, count):
    cases = [json.dumps(run.made(kind, seed, n), ensure_ascii=False) + '\n' for n in range(start, start + count)]
    folder = work / f'{kind}-{seed}-{start}'
    folder.mkdir(parents=True, exist_ok=True)
    known = Known(folder, cases, first)
    rows = set_with([second], cases, folder)
    losses, others, gains, excused, equal = [], [], [], [], collections.Counter(cases=count)
    for n, (case, row) in enumerate(zip(cases, rows, strict=True)):
        case, before, after = json.loads(case), known.found['first'][n], known.answer(n, row)
        place = (case['key'], case.get('letters', ''))
        equal.update(before=before['equal'], after=after['equal'])
        wrong = judge(known.found['reference'][n], before, after)
        if any(w[0] == 'other words' for w in wrong):
            # FIRST and 1.x can be the ones that leave words out.
            tree = json.loads(set_with([second], [large(case)], folder)[0])['tree']
            if tree and faults.counts(tree)['letters'] == after['counts']['letters']:
                wrong = [w for w in wrong if w[0] != 'other words']
        if wrong and shown(known.found['reference'][n], before, after):
            excused += [(*place, *w) for w in wrong if w[0] not in NEVER]
            wrong = [w for w in wrong if w[0] in NEVER]
        if wrong and trial:
            # What the engine with the faults of 1.x loses as well is a loss.
            row = set_with([trial], [cases[n]], folder)[0]
            left = {*NEVER} | {w[0] for w in judge(known.found['reference'][n], before, known.answer(n, row))}
            excused += [(*place, *w) for w in wrong if w[0] not in left]
            wrong = [w for w in wrong if w[0] in left]
        losses += [(*place, *w) for w in wrong]
        if not after['equal']:
            others.append((*place, after['why']))
        elif not before['equal']:
            gains.append(case['key'])
    known.keep()
    if edits:
        run.NATIVE = second
        (folder / f'{kind}.jsonl').write_text(''.join(cases), encoding='utf-8')
        for row in run.edited(kind, cases, folder, edits, True)['wrong']:
            key = re.match(rf'{re.escape(kind)} \d+/\d+', row)
            losses.append((key[0] if key else f'{kind} {seed}/{start}', '', 'wrong edit', row))
        for left in folder.glob(f'{kind}.*'):
            left.unlink()
    return kind, equal, losses, others, gains, excused


def order(row):
    kind, place = row[0].split()
    return [kind, *(int(n) for n in place.split('/'))]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('first', type=pathlib.Path)
    ask.add_argument('second', type=pathlib.Path)
    ask.add_argument('--seeds', type=int, nargs='+', default=[1, 4, 6, 7, 8])
    ask.add_argument('--count', type=int, default=200, help='documents of each kind of documents.py and seed')
    ask.add_argument('--small', type=int, default=1000, help='documents of small.py for each seed')
    ask.add_argument('--grid', type=int, default=200, help='documents of each kind of grids.py and seed')
    ask.add_argument('--full', action='store_true', help='also every document of the patterns of grids.py')
    ask.add_argument('--edits', type=int, default=0, help='edit each document this often')
    ask.add_argument('--kinds', nargs='+', help='only these kinds')
    ask.add_argument('--jobs', type=int, default=4)
    ask.add_argument('--trial', type=pathlib.Path, help='SECOND with as-1x.patch: what it does not lose is a fault of 1.x')
    ask.add_argument('--work', type=pathlib.Path)
    ask.add_argument('--report', type=pathlib.Path, help='a file for each loss and each other difference')
    asked = ask.parse_args()
    first, second = asked.first.resolve(), asked.second.resolve()
    trial = asked.trial and asked.trial.resolve()
    for program in (first, second, trial):
        if program is not None and not (program.is_file() and os.access(program, os.X_OK)):
            ask.error(f'not an executable: {program}')
    if asked.jobs < 1 or min(asked.edits, asked.count, asked.grid, asked.small) < 0:
        ask.error('jobs must be positive and counts must be non-negative')
    if len(set(asked.seeds)) != len(asked.seeds):
        ask.error('each seed must be distinct')
    accepted = {case for group in json.loads((HERE / 'accepted-losses.json').read_text()) for case in group['cases']}
    sizes = {**dict.fromkeys(documents.KINDS, asked.count), 'small': asked.small, **dict.fromkeys(grids.KINDS, asked.grid)}
    if asked.kinds:
        unknown = set(asked.kinds) - sizes.keys()
        if unknown:
            ask.error('unknown kinds: ' + ', '.join(sorted(unknown)))
        sizes = {kind: sizes[kind] for kind in asked.kinds}
    parts = [(kind, seed, start, min(CHUNK, count - start))
             for kind, count in sizes.items() for seed in asked.seeds for start in range(0, count, CHUNK)]
    for kind in grids.FULL if asked.full else ():
        if kind in sizes:
            count = grids.size(kind)
            parts += [(kind, 0, start, min(CHUNK, count - start)) for start in range(0, count, CHUNK)]
    if not parts:
        ask.error('no documents selected')
    work = (asked.work or pathlib.Path(tempfile.mkdtemp())).resolve()
    # The slowest ones last, so that the first answers come soon.
    parts.sort(key=lambda part: part[0] in documents.KINDS)
    totals, losses, others, gains, excused = collections.defaultdict(collections.Counter), [], [], [], []
    with concurrent.futures.ProcessPoolExecutor(asked.jobs) as pool:
        for part in concurrent.futures.as_completed([pool.submit(chunk, work, first, second, trial, asked.edits, *part) for part in parts]):
            kind, equal, lost, rest, more, faults_of_1x = part.result()
            excused += faults_of_1x
            totals[kind].update(equal)
            losses += lost
            others += rest
            gains += more
    for kind in sizes:
        t = totals[kind]
        print(f'{kind:15} cases {t["cases"]:5} equal before {t["before"]:5} after {t["after"]:5}')
    print(f'{"all":15}', *(f'{name} {sum(t[name] for t in totals.values())}' for name in ('cases', 'before', 'after')))
    wrong = sorted((loss for loss in losses if loss[0] not in accepted or loss[2] in NEVER), key=order)
    groups = collections.defaultdict(list)
    for key, name, what, why in wrong:
        groups[what].append(f'{key} [{name}] {why}')
    for what, rows in sorted(groups.items()):
        print(f'{what}: {len(rows)}', *rows, sep='\n  ')
    print(f'{len(wrong)} failures in {len({w[0] for w in wrong})} documents, {len(losses) - len(wrong)} accepted, '
          f'{len(excused)} where 1.x or the trial shows the fault')
    if asked.report:
        asked.report.write_text(json.dumps({'losses': sorted(losses, key=order), 'others': sorted(others, key=order), 'gains': gains, 'excused': sorted(excused, key=order)},
                                           ensure_ascii=False, indent=1))
    if not asked.work:
        shutil.rmtree(work)
    sys.exit(bool(wrong))


if __name__ == '__main__':
    main()
