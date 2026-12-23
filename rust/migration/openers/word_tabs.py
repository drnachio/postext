"""Verify Word label text, title ownership and statement maps from both writers."""
from argparse import ArgumentParser
import base64
from collections import Counter
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import zlib

from exchange import check, digest, name, values
from figure_fields import fingerprint, timing, units
from figure_returns import FILES
from run_returns import CASES as STATEMENTS
from word_sections import compare

CASES = json.loads(Path(__file__).with_name('word-tabs.json').read_text())


def projection(path, cases=CASES):
    case = path.parent.name
    with ZipFile(path) as book:
        doc = ET.fromstring(book.read('word/document.xml'))
        data = ET.fromstring(book.read('customXml/item1.xml'))
        source = json.loads(zlib.decompress(base64.b64decode(data.text), -15))
    check(source['snapshot']['chapters'][0]['markdown'] == cases[case]['markdown'], path)
    names = Counter(values(doc, 'bookmarkStart', 'name'))
    titles, stories, repeats = [], [], []
    for field in source['fragments']:
        check(names['_ptx_' + field['id']] == 1, path, field['id'])
        old, length, seen = field['m'], units(field['text']), set()
        check(sum(old[1::2]) == length and len(old) % 2 == 0, path, field)
        at, end = field['range']
        for pos, count in zip(old[::2], old[1::2]):
            check(count > 0 and (pos == -1 or at <= pos <= pos + count <= end), path, field)
            if pos == -1:
                continue
            for i in range(pos, pos + count):
                if i in seen:
                    repeats.append(i)
                seen.add(i)
        role = field.get('role', '')
        row = [role, field['text'], field['target'], field['range'], old, field.get('atoms')]
        if role == 'callout' or role.startswith(('attr:callout:', 'style:callout:')):
            titles.append(row)
        elif role != 'label':
            stories.append(row)
    visible = ''.join(e.text or '' if name(e) == 't' else ' ' if name(e) in ('p', 'tab', 'br') else ''
                      for e in doc.iter())
    return dict(words=' '.join(visible.split()), titles=titles, stories=stories, overlaps=len(repeats))


def statements(key, row, detached):
    """Compare every mapped UTF-16 unit, including the first and last scalar."""
    source = CASES[key]['markdown'].encode('utf-16-le')
    origins = []
    for _, text, target, span, runs, atoms in row['stories']:
        raw = text.encode('utf-16-le')
        check(not atoms, key, 'spurious atom', atoms)
        index, seen = 0, []
        for pos, count in zip(runs[::2], runs[1::2]):
            if pos >= 0:
                check(source[pos*2:(pos+count)*2] == raw[index*2:(index+count)*2], key, pos)
                seen.extend(range(pos, pos+count))
            index += count
        if seen:
            check(target == dict(kind='markdown', chapter=0), key, target)
            check([min(seen), max(seen)+1] == span and seen == sorted(set(seen)), key, span)
            origins.extend(seen)
        else:
            check(detached and key == 'runList' and target == dict(kind='generated'), key, target)
            check(text == 'Lemma\u00a01 (The coast).' and span == [0, 0] and runs == [-1, units(text)],
                  key, text, span, runs)
    # Authored units should be identical across the two writers. Count
    # only active body and list characters, excluding syntax and markup.
    md = CASES[key]['markdown']
    expected = []
    start = 0
    for line in md.splitlines(keepends=True):
        if not line.startswith(':::') and line.strip():
            expected += [start+i for i in range(units(line.rstrip('\n')))
                         if source[(start+i)*2:(start+i+1)*2] != b'*\0'
                         and not (i < 2 and line.startswith(('- ', '> ')))]
        start += units(line)
    check(origins == expected, key, origins, expected)
    if detached and key == 'runList':
        check(sum(r[2]['kind'] == 'generated' for r in row['stories']) == 1, key, 'missing label')


def read(folder):
    files, rows = {}, {}
    for case in CASES:
        for file in FILES:
            path = folder / case / file
            key = f'{case}/{file}'
            files[key] = digest(path.read_bytes())
            rows[key] = projection(path)
    fixed = {k: v for k, v in rows.items() if k.endswith(FILES[2])}
    repeated = {k: v['overlaps'] for k, v in fixed.items() if v['overlaps']}
    related = {k: v for k, v in fixed.items() if k.split('/')[0] in STATEMENTS}
    logical = {k: v for k, v in rows.items() if k not in fixed}
    titles = {k: v for k, v in fixed.items() if k not in related}
    return rows, dict(files=fingerprint(files), logical=fingerprint(logical),
                      statements=fingerprint(related), callouts=fingerprint(titles),
                      visible=fingerprint({k: v['words'] for k, v in fixed.items()}),
                      fields=sum(len(v['titles']) for v in fixed.values()), repeated=repeated)


def original_controls(old, new):
    """Sample all parts. Only the embedded map may differ in 14 facsimiles."""
    for host in old:
        changed = []
        for case in CASES:
            for file in FILES:
                left, right = old[host] / case / file, new[host] / case / file
                if left.read_bytes() == right.read_bytes():
                    continue
                check(file == FILES[2] and host in ('wasm', 'native'), case, file, host)
                with ZipFile(left) as before, ZipFile(right) as after:
                    check(before.namelist() == after.namelist(), case)
                    parts = [k for k in before.namelist() if before.read(k) != after.read(k)]
                    check(parts == ['customXml/item1.xml'], case, parts)
                changed.append(case)
        expected = set(STATEMENTS) - {'literal'} if host in ('wasm', 'native') else set()
        check(set(changed) == expected, host, changed)
        print(host, 'map-only changes', len(changed))


def main():
    parser = ArgumentParser(description=__doc__)
    for key in ('hosts', 'direct', 'bare'):
        parser.add_argument(key, type=Path)
    for key in ('output', 'before', 'check'):
        parser.add_argument('--' + key, type=Path)
    parser.add_argument('--original', nargs=3, type=Path, metavar=('HOSTS', 'DIRECT', 'BARE'))
    parser.add_argument('--require-statements', action='store_true')
    parser.add_argument('--require-titles', action='store_true')
    parser.add_argument('--require-detached', action='store_true')
    parser.add_argument('--previous', type=Path, help='previous Rust writer for the detached paragraph check')
    args = parser.parse_args()
    roots = dict(wasm=args.hosts / 'wasm', native=args.hosts / 'native', direct=args.direct, bare=args.bare)
    if args.original:
        old, direct_dir, bare_dir = args.original
        original_controls(dict(wasm=old / 'wasm', native=old / 'native', direct=direct_dir, bare=bare_dir), roots)
    result = dict(inputs=fingerprint(CASES))
    host, result['wasm'] = read(roots['wasm'])
    direct, result['direct'] = read(roots['direct'])
    for h, earlier in [('native', 'wasm'), ('bare', 'direct')]:
        check(read(roots[h])[1] == result[earlier], h, 'pair mismatch')
    delta = result['comparison'] = compare(host, direct)
    print(delta['matches'], delta['different'])
    for h in ('wasm', 'direct'):
        print(h, 'facsimile fields', result[h]['fields'], 'overlapping maps', len(result[h]['repeated']))
        if args.require_statements or args.require_detached:
            check(not result[h]['repeated'], h, result[h]['repeated'])
            rows = host if h == 'wasm' else direct
            for key in STATEMENTS:
                statements(key, rows[key + '/facsimile.docx'], h == 'wasm' or args.require_detached)
    if args.previous:
        changed = [key for key in direct if (args.previous / key).read_bytes() != (args.direct / key).read_bytes()]
        check(changed == ['runList/facsimile.docx'], changed)
    if args.require_detached:
        case = 'runList/facsimile.docx'
        check(host[case]['stories'] == direct[case]['stories'], case, direct[case]['stories'])
    if args.before:
        old = json.loads(args.before.read_text())
        check(result['inputs'] == old['inputs'], 'cases changed')
        for h in ('wasm', 'direct'):
            fields = ('logical', 'statements') if args.require_titles else ('logical', 'callouts', 'visible')
            if args.require_detached:
                fields = ('logical', 'callouts')
            for field in fields:
                check(old[h][field] == result[h][field], h, field)
        if args.require_titles:
            check(result['wasm'] == old['wasm'], 'reference changed')
    for key, fields in delta['files'].items():
        if key.split('/')[0] in STATEMENTS and key.endswith(FILES[2]):
            continue
        if not key.endswith(FILES[2]) or args.require_titles:
            for field in fields:
                check(False, key, field, host[key][field], direct[key][field])
    if args.check:
        old = json.loads(args.check.read_text())
        for key in result:
            check(result[key] == old[key], key)
    if args.output:
        result['medians'] = {h: timing(d, CASES) for h, d in roots.items()}
        with args.output.open('x') as out:
            print(json.dumps(result, indent=2), file=out)


if __name__ == '__main__':
    main()
