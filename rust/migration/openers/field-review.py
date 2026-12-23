"""Attribute edits in genuine Word exports. Mutate visible runs only."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import review


# Independent expectations. A rejected value must not suppress a body edit.
CASES = {
    'first': ('A Cape Verde', 'A Cape Verde'),
    'last': ('Cape Verde today', 'Cape Verde today'),
    'delete': ('', ''),
    'quotes': ('Cape "Verde"', 'Cape “Verde”'),
    'both': ('"Cape Verde"', '“Cape Verde”'),
    'initial': ('"Cape" Verde', '“Cape” Verde'),
    'close': ('Cape—"Verde"', 'Cape—“Verde”'),
    'unicode': ('🌊 Cape Verde', '🌊 Cape Verde'),
    'same': ('First light', 'First light'),
    'bothfields': ('East Cape Verde', 'East Cape Verde'),
    'braces': ('Cape {verde}', None),
    'break': ('Cape</w:t><w:br/><w:t>Verde', None),
    'neighbor': ('Cape }', None),
}


def require(ok, *message):
    if not ok:
        raise ValueError(message)


def sources(args):
    flow = ('manuscript', 'book')
    fixed = ('facsimile', 'embedded') if args.plates else ('facsimile',)
    yield 'original', flow + fixed
    if args.both or args.plates:
        yield 'direct', flow + fixed if args.both else fixed


def prepare(hosts, direct, folder, args):
    fixture = json.loads(Path(__file__).with_name('publication.json').read_text())
    folder.mkdir()
    with (folder / 'requests').open('x') as out:
        for host, names in sources(args):
            root = hosts / 'wasm' if host == 'original' else direct
            for span in ('page', 'column'):
                for name in names:
                    for case, (new, _) in CASES.items():
                        key = '-'.join((host, span, name, case))
                        changes = [('Cape Verde', new)]
                        if case == 'bothfields':
                            changes.append(('First light', 'First light west'))
                        if case == 'neighbor':
                            changes.append(('Study the diagram.', 'Study the map.'))
                        data = review.rewrite(root / span / (name + '.docx'), changes)
                        require(data, key)
                        (folder / (key + '.docx')).write_bytes(data)
                        print(json.dumps(dict(id=key, chapters=[dict(
                            id='body.md', title='', markdown=fixture['markdown'])])), file=out)


def answer(markdown, key):
    kind = key.split('-')[-1]
    expected = CASES[kind][1]
    if kind == 'bothfields':
        markdown = markdown.replace('First light', 'First light west', 1)
    if kind == 'neighbor':
        markdown = markdown.replace('Study the diagram.', 'Study the map.')
    if expected is not None:
        markdown = markdown.replace('Cape Verde', expected, 1)
    return markdown


def check(args):
    folder = args.folder
    fixture = Path(__file__).with_name('publication.json')
    source = json.loads(fixture.read_text())['markdown']
    hosts = ['wasm', 'native', 'direct', 'bare']
    samples = {}
    for host in hosts:
        lines = (folder / (host + '.jsonl')).read_text().splitlines()
        samples[host] = {r['id']: r for r in map(json.loads, lines)}
        require(len(lines) == len(samples[host]), host)
    expected = {f'{edition}-{span}-{name}-{case}' for edition, names in sources(args)
                for span in ('page', 'column') for name in names for case in CASES}
    require(all(set(s) == expected for s in samples.values()), 'inputs')
    controls, results, times = {}, {}, {k:{} for k in hosts}
    faults = {'js':[], 'rust':[]}
    reports = []
    for key in sorted(expected):
        controls[key] = sha256((folder / (key + '.docx')).read_bytes()).hexdigest()
        result = {h: rows[key]['result'] for h, rows in samples.items()}
        require(result['wasm'] == result['native'] and result['direct'] == result['bare'], key)
        js, rust = result['native'], result['direct']
        wanted = answer(source, key)
        for group, row in [('js', js), ('rust', rust)]:
            if row['markdown'] != wanted or row['changed'] != (wanted != source):
                faults[group].append(key)
            if args.require:
                rejected = [item['reason'] for item in row['edits'] if item['status'] == 'rejected']
                invalid = CASES[key.split('-')[-1]][1] is None
                require(rejected == (['heading-attribute'] if invalid else []), key, group, rejected)
        if js != rust:
            reports.append(key)
        raw = dict(js=js, rust=rust)
        if js != rust or key in faults['js'] or key in faults['rust']:
            results[key] = raw
        else:
            results[key] = sha256(json.dumps(raw, ensure_ascii=False, sort_keys=True).encode()).hexdigest()
        if args.output:
            for host in hosts:
                row = samples[host][key]
                require(len(row['ms']) == 3, 'timing', key)
                times[host][key] = {k:v for k,v in row.items() if k not in ('id', 'result')}
    data = dict(source=sha256(fixture.read_bytes()).hexdigest(), inputs=controls,
                results=results, errors=faults, reportDifferences=reports)
    if args.before:
        old = json.loads(args.before.read_text())
        require(old['source'] == data['source'], 'source')
        for k, sha in old['inputs'].items():
            require(controls[k] == sha, 'input', k)
    if args.sizing:
        old = json.loads(args.sizing.read_text())
        require(all(old[k] == v for k, v in data.items() if k != 'inputs'), 'different review outcome')
        for k, sha in controls.items():
            fixed = '-facsimile-' in k or '-embedded-' in k
            require((old['inputs'][k] != sha) == fixed, k, 'unexpected input change')
    if args.check:
        old = json.loads(args.check.read_text())
        require(all(old[k] == v for k,v in data.items()), 'evidence')
    print(len(expected), 'cases per host,', {k:len(v) for k,v in faults.items()}, 'wrong chapters,',
          len(reports), 'report differences')
    if args.require:
        require(not any(faults.values()), faults)
        require(not reports, reports)
    if args.output:
        with args.output.open('x') as out:
            json.dump(dict(data, unit='ms', samples=101, warmups=5, percentiles=[50,95,99], timings=times),
                      out, ensure_ascii=False, indent=2)
            out.write('\n')


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('folder', type=Path)
    parser.add_argument('--prepare', type=Path, nargs=2)
    parser.add_argument('--both', action='store_true')
    parser.add_argument('--plates', action='store_true', help='include both writers and font embedding in fixed mode')
    for flag in ('output', 'before', 'check', 'sizing'):
        parser.add_argument('--' + flag, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    if args.prepare:
        prepare(*args.prepare, args.folder, args)
    else:
        check(args)
