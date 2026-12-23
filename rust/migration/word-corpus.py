"""Verify complete, private Word review recordings without publishing manuscripts."""
from argparse import ArgumentParser
from collections import Counter
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile


def require(ok, *message):
    if not ok:
        raise ValueError(message)


def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def digest(values):
    data = json.dumps(sorted(values), separators=(',', ':'), ensure_ascii=False)
    return hashlib.sha256(data.encode()).hexdigest()


def parts(path):
    # A test edit can change the ZIP timestamp. Verify every expanded
    # member, including media, embedded export maps and relationships.
    with ZipFile(path) as z:
        names = z.namelist()
        require(len(names) == len(set(names)), 'duplicate member', path)
        for name in sorted(names):
            with z.open(name) as f:
                yield name, hashlib.file_digest(f, 'sha256').hexdigest()


def load(folder, variant, report='final.jsonl'):
    docs, manifests = {}, {}
    for p in sorted(folder.glob(variant + '-??????.json')):
        book = json.loads(p.read_bytes())
        name = book['name']
        require(book['variant'] == variant and name not in manifests, p)
        manifests[name] = sha(p)
        for i in range(len(book['changes']) + 1):
            key = p.stem if i == 0 else f'{p.stem}-{i}'
            docs[key] = (name, i, len(book['chapters']))
    require(len(docs) == len(list(folder.glob(variant + '-*.docx'))), 'missing manifest', folder)
    rows = {}
    for line in (folder / report).read_text().splitlines():
        row = json.loads(line)
        key = row['id']
        if not key.startswith(variant + '-'):
            continue
        require(key in docs and key not in rows, folder, key)
        require(set(row) <= {'readUs', 'applyUs', 'id', 'bytes', 'book', 'chapters', 'review', 'recoveredCodeRanges'},
                'review discrepancy', folder, key)
        require((row['book'], row['review'], row['chapters']) == docs[key], 'book identity', key)
        file = folder / (key + '.docx')
        require(row['bytes'] == file.stat().st_size, 'archive length', file)
        rows[key] = row
    require(docs and rows.keys() == docs.keys(), 'partial probe', folder, variant)
    return manifests, rows


def summary(data):
    originals = [v for v in data.values() if not v['review']]
    return dict(books=len(originals), chapters=sum(r['chapters'] for r in originals),
                edits=len(data) - len(originals), returns=len(data), bytes=sum(r['bytes'] for r in data.values()),
                recoveredReturns=sum(r.get('recoveredCodeRanges', 0) > 0 for r in data.values()),
                recoveredOnOriginals=sum(r.get('recoveredCodeRanges', 0) for r in originals))


def times(data):
    def stats(seq):
        xs = sorted(seq)
        return [xs[round((len(xs) - 1) * p / 100)] for p in (50, 95, 99, 100)]
    return dict(readUs=stats(r['readUs'] for r in data.values()),
                applyUs=stats(r['applyUs'] for r in data.values()),
                totalUs=stats(r['readUs'] + r['applyUs'] for r in data.values()))


def collect(variant, root, historic, log):
    inputs, proofs, byte_ids = [], [], []
    counts = Counter()
    rows = dict(wasm={}, native={})
    groups = {}
    paths = {h: {p.parent.name: p.parent for p in (root/h).glob('*/final.jsonl')} for h in rows}
    require(paths['wasm'].keys() == paths['native'].keys(), 'groups', variant)
    for group in sorted(paths['wasm']):
        a, b = paths['wasm'][group], paths['native'][group]
        m, first = load(a, variant)
        n, second = load(b, variant)
        require(m == n and first.keys() == second.keys(), 'JS records', variant, group)
        inputs.extend(m.items())
        groups[group] = summary(first)
        for key, r in first.items():
            label = (r['book'], r['review'])
            require(label not in rows['wasm'], 'duplicate return', label)
            other = second[key]
            require(all(other[k] == r[k] for k in ('book', 'chapters', 'review')), key)
            require(r.get('recoveredCodeRanges', 0) == other.get('recoveredCodeRanges', 0) == 0,
                    'unexpected historical code recovery', variant, group, key)
            rows['wasm'][label], rows['native'][label] = r, other
            x, y = a/(key + '.docx'), b/(key + '.docx')
            raw = sha(x)
            members = list(parts(x)) if r['review'] else None
            if raw == sha(y):
                counts['identicalZip'] += 1
            else:
                require(members is not None and members == list(parts(y)), 'different host packages', group, key)
                counts['sameMembers'] += 1
            if members is None:
                byte_ids.append((*label, raw))
            proofs.append((*label, raw if members is None else digest(members)))
    info = summary(rows['wasm'])
    require(info['books'] == 664 and info['chapters'] == 1664 and
            info['edits'] == {'semantic': 922, 'formatted': 914}[variant], 'incomplete recording', info)
    info.update(groups=groups, pairing=dict(counts), manifests=digest(inputs),
                uneditedPackages=digest(byte_ids), reviews=digest(proofs))
    if historic:
        m, older = load(historic, variant, log)
        require(sorted(m.items()) == sorted(inputs), 'historical source and edit manifests', variant)
        records = {(r['book'], r['review']): r for r in older.values()}
        require(len(records) == len(older) and records.keys() == rows['wasm'].keys(), 'historical keys', variant)
        previous = summary(records)
        previous['uneditedPackages'] = digest(
            (r['book'], r['review'], sha(historic / (r['id'] + '.docx')))
            for r in older.values() if not r['review'])
        info['historical'] = previous
        rows['historical'] = records
    return info, {host: times(data) for host, data in rows.items()}


def main():
    parser = ArgumentParser()
    for arg in ('formatted', 'semantic', 'historical', 'output', 'check'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--log', default='final.jsonl', help='combined historical replay filename')
    parser.add_argument('--current-only', action='store_true', help='check the two current recordings without private historical files')
    args = parser.parse_args()
    require(not args.current_only or (args.check and not args.historical and not args.output), 'current-only check')
    evidence, metrics = {}, {}
    for variant in ('formatted', 'semantic'):
        if root := getattr(args, variant):
            info, metrics[variant] = collect(variant, root, args.historical, args.log)
            evidence[variant] = info
            print(variant, info['books'], 'books,', info['returns'], 'returns per host,', info['pairing'])
    require(evidence, 'no input')
    if args.check:
        old = json.loads(args.check.read_text())['evidence']
        if args.current_only:
            for info in old.values():
                del info['historical']
            print('Checking current recordings only. Historical files were not verified.')
        # The wall-clock DOS date in edited ZIPs can match in quick runs.
        # Originals must match byte for byte. The reviews digest covers
        # all member names and expanded bytes of every edited return.
        for variant, info in old.items():
            if variant in evidence:
                info['pairing'] = evidence[variant]['pairing']
        require(old == evidence, 'recording changed')
    if args.output:
        with args.output.open('x') as out:
            json.dump(dict(evidence=evidence, percentiles=[50, 95, 99, 100], measurements=metrics), out, indent=2)
            out.write('\n')


if __name__ == '__main__':
    main()
