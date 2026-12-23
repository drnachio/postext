"""Replay both Word writers, including the preview with overlapping maps."""
from argparse import ArgumentParser
from pathlib import Path
import json
from hashlib import sha256
from review import CHANGES


def check(ok, label):
    if not ok:
        raise AssertionError(label)


def load(folder, host):
    lines = (folder / (host + '.jsonl')).read_text().splitlines()
    rows = {r['id']: r for r in map(json.loads, lines)}
    check(len(rows) == len(lines) > 0, host)
    return rows


def desired(key, source):
    edition, _, _, change = key.split('-')
    text = source
    for old, new in CHANGES[change]:
        if old == 'Navigation' or (edition == 'preview' and old != 'Study the diagram.'):
            continue
        text = text.replace(old, new, 1)
    return text


def main():
    parser = ArgumentParser()
    parser.add_argument('folder', type=Path)
    for name in ['before', 'check', 'output']:
        parser.add_argument('--' + name, type=Path)
    parser.add_argument('--require', action='store_true')
    parser.add_argument('--exchange', action='store_true')
    args = parser.parse_args()
    hosts = ['wasm', 'native', 'direct', 'bare']
    runs = {h: load(args.folder, h) for h in hosts}
    fixture = Path(__file__).with_name('publication.json')
    source = json.loads(fixture.read_text())['markdown']
    expected = set()
    for edition in ('original', 'direct' if args.exchange else 'preview'):
        for span in ('page', 'column'):
            for mode in (('facsimile','manuscript','book') if args.exchange else ('facsimile',)):
                for change in CHANGES:
                    if mode == 'manuscript' and any(old == 'Navigation' for old, _ in CHANGES[change]):
                        continue
                    expected.add('-'.join([edition, span, mode, change]))
    keys = sorted(runs['direct'])
    if not args.exchange or args.require:
        check(set(keys) == expected, ('missing or extraneous cases', set(keys) ^ expected))
    check(all(sorted(r) == keys for r in runs.values()), 'different inputs')
    controls = {k: sha256((args.folder / (k+'.docx')).read_bytes()).hexdigest() for k in keys}
    same, found, faults, mismatches = 0, {}, {}, []
    for key in keys:
        left, right = (runs[h][key]['result'] for h in ['native','direct'])
        check(left == runs['wasm'][key]['result'], ('JS',key))
        check(right == runs['bare'][key]['result'], ('Rust',key))
        same += int(left['markdown'] == right['markdown'])
        if left != right:
            mismatches.append(key)
        expected_text = desired(key, source)
        for group, result in [('js',left), ('rust',right)]:
            if result['markdown'] != expected_text:
                faults.setdefault(group, []).append(key)
            if args.require and key.startswith('preview-') and key.split('-')[-1] not in ('body', 'unchanged'):
                check(any(edit.get('status') == 'rejected' and edit.get('reason') == 'ambiguous-heading-map'
                          for edit in result['edits']), ('rejection', key, group))
        if args.require and not args.exchange:
            check(all(left[name] == right[name] for name in ('edits', 'markdown', 'changed')), ('edit report', key))
            extra = (key.startswith('preview-') and key.split('-')[-1] not in ('body', 'unchanged'))
            check(not left['diagnostics'], ('JS diagnostics', key))
            check(right['diagnostics'] == (['docxAmbiguousHeading'] if extra else []), ('Rust diagnostics',key))
        if key.startswith('original-') and not args.exchange:
            check(left == right and right['markdown'] == expected_text, ('original',key))
        found[key] = dict(js=left, rust=right)
    digest = lambda ob: sha256(json.dumps(ob, ensure_ascii=False, sort_keys=True).encode()).hexdigest()
    results = {key: digest(value) for key,value in found.items()}
    for key in mismatches:
        results[key] = found[key]
    summary = dict(source=sha256(fixture.read_bytes()).hexdigest(), inputs=controls,
                   missing=sorted(expected-set(keys)), sameMarkdown=same, observed=results, faults=faults)
    if args.before:
        old = json.loads(args.before.read_text())
        check(old['source'] == summary['source'], 'source')
        for k, sha in old['inputs'].items():
            if k.startswith(('original-', 'preview-')):
                check(sha == controls[k], ('changed control',k))
                if k.startswith('original-') and not args.exchange:
                    check(old['observed'][k] == results[k], ('old result', k))
    if args.check:
        old = json.loads(args.check.read_text())
        check(all(old[key] == v for key, v in summary.items()), 'review evidence')
    print(len(keys), 'edits and no-op controls per host,', same, 'identical chapters,',
          {k:len(v) for k,v in faults.items()}, 'unexpected chapters,', len(mismatches), 'different reports')
    if args.require:
        check(not faults, faults)
    if args.output:
        times = {}
        for host, rows in runs.items():
            times[host] = {}
            for key, record in rows.items():
                check(len(record['ms']) == 3, ('timing',key))
                times[host][key] = {k:v for k,v in record.items() if k not in ('id', 'result')}
        with args.output.open('x') as out:
            json.dump(dict(summary,unit='ms',samples=101,warmups=5,percentiles=[50,95,99],timings=times),
                      out,ensure_ascii=False,indent=2)
            out.write('\n')


if __name__ == '__main__':
    main()
