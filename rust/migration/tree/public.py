#!/usr/bin/env python3
"""Compare the published chapters set by 1.x and by one or two native engines.

    public.py faces                      fetch the pinned faces that are missing
    public.py run WORK NATIVE [BEFORE]   compare, with the trees kept in WORK

NATIVE and BEFORE are builds of the example `document_tree`. The trees of 1.x
in WORK are used again. With BEFORE the command fails when a chapter that was
equal to 1.x with it is not equal any more. The variables are those of
`openers/faces.mjs`. LANGUAGES names the editions to read, all of them if it
is not set, and JOBS the processes to use. WORK keeps the parts that its first
run made, whatever JOBS is later, and all of them are compared.
"""
import collections, hashlib, json, os, pathlib, shutil, subprocess, sys
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
JOBS = int(os.environ.get('JOBS', 5))


def missing(fonts):
    """The pinned faces that are not in the folder, or not as they were pinned."""
    for name in ('public-faces', 'recipe-faces'):
        for face in json.loads((HERE.parent / f'openers/{name}.json').read_text()):
            file = fonts / face['file']
            if not file.exists() or hashlib.sha256(file.read_bytes()).hexdigest() != face['sha256']:
                yield face


def faces(fonts):
    wanted = list(missing(fonts))
    kept = pathlib.Path.home() / '.cache/postext/fonts'
    for face in wanted:
        # `public/…` is the cache of the command, which may have it already.
        file, own = fonts / face['file'], kept / face['file'].removeprefix('public/')
        if own.exists() and hashlib.sha256(own.read_bytes()).hexdigest() == face['sha256']:
            file.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(own, file)
    families = sorted({face['family'] for face in missing(fonts)})
    bun = ROOT / 'packages/postext-cli/node_modules/.bin/bun'

    def fetch(family):
        done = subprocess.run([bun, ROOT / 'packages/postext-cli/src/main.ts', 'fonts', family, '--cache-dir', fonts / 'public'],
                              capture_output=True, text=True)
        return family, done.returncode, done.stderr[-200:]

    with ThreadPoolExecutor(4) as pool:
        for family, code, error in pool.map(fetch, families):
            if code:
                print(family, error)
    left = [face['file'] for face in missing(fonts)]
    print(len(wanted), 'faces were missing,', len(left), 'still are', *left[:20])
    return bool(left)


def rules():
    sys.path.insert(0, str(HERE.parent / 'random'))
    import run
    return run


def verdict(row):
    key, a, b = row
    run = rules()
    a, b = json.loads(a), json.loads(b)
    if not key == a['key'] == b['key']:
        raise ValueError(f"chapter mismatch: {key}, {a['key']}, {b['key']}")
    if a['tree'] is None or b['tree'] is None:
        return key, 'refused' if a['tree'] is b['tree'] else 'different', []
    found, painted = run.differences(a['tree'], b['tree'], key)
    if not found:
        return key, 'equal', []
    return key, 'different' if painted or not run.same_lines(a['tree'], b['tree']) else 'sameLook', found[:3]


def keys(rows):
    names = [json.loads(row)['key'] for row in rows]
    if not names or len(set(names)) != len(names):
        raise ValueError('expected a non-empty list of distinct chapter keys')
    return names


def parts(work):
    """How many parts WORK has. They hold every chapter, or nothing is compared."""
    count = len(list(work.glob('in.*.jsonl')))
    if count:
        chapters = keys((work / 'all.jsonl').read_text(encoding='utf-8').splitlines())
        if sorted(keys(lines(work, 'in', count))) != sorted(chapters):
            sys.exit(f'the parts in {work} do not hold the chapters of its all.jsonl: start with an empty folder')
    return count


def lines(folder, name, count):
    for part in range(count):
        with open(folder / f'{name}.{part}.jsonl', encoding='utf-8') as file:
            yield from file


def run(work, native, before=None):
    work.mkdir(parents=True, exist_ok=True)
    node = lambda *command: subprocess.run(['node', *map(str, command)], check=True, cwd=HERE)
    count = parts(work)
    if not count:
        node('public.mjs', work / 'all.jsonl', *os.environ.get('LANGUAGES', '').split())
        cases = sorted((work / 'all.jsonl').read_text(encoding='utf-8').splitlines(True), key=len, reverse=True)
        keys(cases)
        count = min(JOBS, len(cases))
        for part in range(count):
            (work / f'in.{part}.jsonl').write_text(''.join(cases[part::count]), encoding='utf-8')

    def one(part):
        given = work / f'in.{part}.jsonl'
        if not (work / f'ref.{part}.jsonl').exists():
            # The engine names the music, 1.x draws it, and both get the drawings.
            wanted = work / f'wanted.{part}.jsonl'
            subprocess.run([native, given, wanted, '--scores'], check=True, stdout=subprocess.DEVNULL)
            node('scores.mjs', given, wanted)
            node('reference.mjs', given, work / f'ref.{part}.part')
            (work / f'ref.{part}.part').rename(work / f'ref.{part}.jsonl')
        for name, program in (('new', native), ('old', before)):
            if program:
                subprocess.run([program, given, work / f'{name}.{part}.jsonl'], check=True, stdout=subprocess.DEVNULL)

    with ThreadPoolExecutor(JOBS) as pool:
        list(pool.map(one, range(count)))
    chapters = keys(lines(work, 'in', count))
    seen = {}
    for name in ('new', *(['old'] if before else [])):
        with ProcessPoolExecutor(JOBS) as pool:
            rows = list(pool.map(verdict, zip(chapters, lines(work, 'ref', count), lines(work, name, count), strict=True), chunksize=4))
        seen[name] = {key: (kind, found) for key, kind, found in rows}
        print(name, len(rows), dict(collections.Counter(kind for _, kind, _ in rows)))
    (work / 'report.json').write_text(json.dumps(seen, ensure_ascii=False, indent=1), encoding='utf-8')
    lost = [key for key, (kind, _) in seen['new'].items() if before and kind != 'equal' and seen['old'][key][0] == 'equal']
    won = [key for key, (kind, _) in seen['new'].items() if before and kind == 'equal' and seen['old'][key][0] != 'equal']
    if before:
        print('equal before and not now', len(lost), 'equal now and not before', len(won))
    for key in lost:
        print(' ', key, *seen['new'][key][1][:1])
    return bool(lost)


if __name__ == '__main__':
    if sys.argv[1:] == ['faces']:
        sys.exit(faces(pathlib.Path(os.environ['POSTEXT_NAMED_FONTS'])))
    if len(sys.argv) not in (4, 5) or sys.argv[1] != 'run':
        sys.exit(__doc__)
    sys.exit(run(pathlib.Path(sys.argv[2]).resolve(), *(pathlib.Path(p).resolve() for p in sys.argv[3:])))
