"""Return two independently changed Word runs that own the same source."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import review


HERE = Path(__file__).parent
SOURCE = json.loads((HERE / 'publication.json').read_text())['markdown']
BASE = 'Cape Verde'
OTHER = 'Cabo Verde'
SEA = 'São Vicente'
# First print, second print, expected Markdown. None means keep the
# current value and report the two conflicting alternatives verbatim.
TRIALS = {
    'idle': (BASE, BASE, BASE),
    'first': (OTHER, BASE, OTHER),
    'last': (BASE, OTHER, OTHER),
    'both': (OTHER, OTHER, OTHER),
    'phrase': (SEA, SEA, SEA),
    'delete': ('', '', ''),
    'empty': (BASE, '', ''),
    'prefix': ('A ' + BASE, 'B ' + BASE, None),
    'reverse': ('B ' + BASE, 'A ' + BASE, None),
    'equal': ('A ' + BASE, 'A ' + BASE, 'A ' + BASE),
    'opposite': ('A ' + BASE, BASE + ' B', None),
    'different': (OTHER, 'Santa Luzia', None),
    'erase': ('', 'New', None),
    'words': (OTHER, 'Cape Cod', None),
    'body': ('A ' + BASE, 'B ' + BASE, None),
    'astral': ('🌊 ' + BASE, '🌊 ' + BASE, '🌊 ' + BASE),
    'unicode': ('🌊 ' + BASE, '🌅 ' + BASE, None),
    'unsafe': ('Cape }', OTHER, None),
    'local': (OTHER, SEA, None),
    'rename': (OTHER, OTHER, BASE),
    'unrelated': (OTHER, OTHER, OTHER),
}


def require(ok, *message):
    if not ok:
        raise ValueError(message)


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, ensure_ascii=False).encode()).hexdigest()


def fixtures(both):
    for origin in (('original', 'direct') if both else ('original',)):
        for mode in ('formatted', 'semantic'):
            for case in TRIALS:
                yield f'{origin}-{mode}-{case}', origin, mode, case


def current(case):
    if case == 'local':
        return SOURCE.replace(BASE, 'Santiago')
    if case == 'rename':
        return SOURCE.replace('lead=', 'region=')
    if case == 'unrelated':
        return 'Local preface\n\n' + SOURCE
    return SOURCE


def prepare(folder, roots):
    require(len(roots) in (1, 2), 'one or two producer directories')
    folder.mkdir()
    with (folder / 'requests').open('x') as out:
        for key, origin, mode, case in fixtures(len(roots) == 2):
            archive = roots[origin == 'direct'] / f'duplicate-{mode}.docx'
            a, b, _ = TRIALS[case]
            changes = [] if case == 'idle' else [
                (BASE, 'reserved text'), (BASE, b), ('reserved text', a)]
            if case == 'body':
                changes.append(('Study the diagram.', 'Study the map.'))
            data = review.rewrite(archive, changes)
            require(data, key)
            (folder / (key + '.docx')).write_bytes(data)
            chapter = dict(id='body.md', title='', markdown=current(case))
            print(json.dumps(dict(id=key, chapters=[chapter])), file=out)


def problems(r, case):
    a, b, expected = TRIALS[case]
    source = current(case)
    answer = source if expected is None else source.replace(BASE, expected, 1)
    if case == 'body':
        answer = answer.replace('Study the diagram.', 'Study the map.')
    if r['markdown'] != answer or r['changed'] != (answer != source):
        yield 'chapter'
    if r['diagnostics']:
        yield 'diagnostic'
    edits = r['edits']
    if case == 'body':
        body = [e for e in edits if e['status'] == 'applied' and e['after'] == 'map']
        if len(body) != 1:
            yield 'body'
        edits = [e for e in edits if e not in body]
    if expected is None:
        start = SOURCE.index(BASE)
        wanted = [dict(chapter='body.md', start=start, end=start + len(BASE), kind='text',
                       before=BASE, after=text, status='conflict', reason='heading-copies')
                  for text in (a, b)]
        if edits != wanted:
            yield 'copies'
    elif case == 'rename':
        if len(edits) != 1 or edits[0]['status'] != 'conflict' or edits[0]['reason'] != 'changed-since-export':
            yield 'rename'
    elif bool(edits) != (case != 'idle') or any(e['status'] != 'applied' for e in edits):
        yield 'duplicate'


def check(args):
    folder = args.folder
    hosts = ('wasm', 'native', 'direct', 'bare')
    samples = {}
    for host in hosts:
        lines = (folder / (host + '.jsonl')).read_text().splitlines()
        samples[host] = {r['id']: r for r in map(json.loads, lines)}
        expected = {key for key, *_ in fixtures(args.both)}
        require(len(lines) == len(expected) and samples[host].keys() == expected, host, 'incomplete')
    inputs, results, errors, differences = {}, {}, {}, []
    times = {h: {} for h in hosts}
    for key, origin, mode, case in fixtures(args.both):
        inputs[key] = dict(package=sha256((folder / (key + '.docx')).read_bytes()).hexdigest(),
                           current=digest(current(case)))
        a, b, c, d = [samples[h][key]['result'] for h in hosts]
        require(a == b and c == d, key, 'host order')
        if a != c:
            differences.append(key)
        for group, r in [('js', a), ('rust', c)]:
            if faults := list(problems(r, case)):
                errors.setdefault(key, {})[group] = faults
        results[key] = digest(a)
        if key in errors or a != c:
            results[key] = a if a == c else dict(js=a, rust=c)
        if origin == 'direct':
            require(results[key] == results[f'original-{mode}-{case}'], 'writer difference', key)
        if args.output:
            for h in hosts:
                row = samples[h][key]
                require(len(row['ms']) == 3, h, key)
                times[h][key] = {k:v for k,v in row.items() if k not in ('id', 'result')}
    data = dict(source=digest(SOURCE), inputs=inputs, results=results, errors=errors,
                differences=differences)
    if args.before:
        old = json.loads(args.before.read_text())
        require(old['source'] == data['source'], 'source')
        for k, control in old['inputs'].items():
            require(inputs[k] == control, 'input', k)
            if k not in old['errors'] and k not in old['differences']:
                require(results[k] == old['results'][k], 'changed good review', k)
    if args.check:
        old = json.loads(args.check.read_text())
        require(all(old[k] == v for k,v in data.items()), 'evidence')
    wrong = sum('chapter' in x['rust'] for x in errors.values() if 'rust' in x)
    print(len(inputs), 'per host,', wrong, 'incorrect Rust chapters,', len(errors),
          'cases with faults,', len(differences), 'cross-reader differences')
    if args.require:
        require(not errors and not differences, errors, differences)
    if args.output:
        with args.output.open('x') as out:
            json.dump(dict(data, unit='ms', samples=101, warmups=5, percentiles=[50,95,99],
                           timings=times), out, ensure_ascii=False, indent=2)
            out.write('\n')


if __name__ == '__main__':
    p = ArgumentParser()
    p.add_argument('folder', type=Path)
    p.add_argument('--prepare', type=Path, nargs='+')
    p.add_argument('--both', action='store_true')
    for flag in ('output', 'before', 'check'):
        p.add_argument('--' + flag, type=Path)
    p.add_argument('--require', action='store_true')
    args = p.parse_args()
    if args.prepare:
        prepare(args.folder, args.prepare)
    else:
        check(args)
