"""Review both producers' real heading stories, including hidden Word runs."""
from argparse import ArgumentParser
from hashlib import sha256
import io
import json
from pathlib import Path
import re
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from review import rewrite

HIDDEN = {
    'hidden-formatted', 'hidden-semantic', 'hidden-number-formatted',
    'hidden-number-semantic', 'cover-formatted', 'without-title-formatted',
}
TITLE = 'First light'
CHANGES = {
    'idle': [], 'body': [('Study the diagram.', 'Study the map.')],
    'rename': [(TITLE, 'First beacon')], 'astral': [(TITLE, '🌊 Dawn')],
    'clear': [(TITLE, '')],
}


def check(ok, *message):
    if not ok:
        raise ValueError(message)


def digest(value):
    return sha256(json.dumps(value, ensure_ascii=False, sort_keys=True).encode()).hexdigest()


def vary(path, case):
    if case in CHANGES:
        return rewrite(path, CHANGES[case])
    out = io.BytesIO()
    with ZipFile(path) as z, ZipFile(out, 'w') as dest:
        for name in z.namelist():
            part = z.read(name)
            if name == 'word/document.xml':
                text = part.decode()
                if case == 'reveal':
                    text = text.replace('<w:vanish/>', '')
                elif case == 'italic':
                    text = text.replace('<w:vanish/>', '<w:i/><w:vanish/>')
                elif case == 'partial':
                    text = text.replace('First light</w:t>', 'First </w:t></w:r><w:r><w:t>light</w:t>', 1)
                else:
                    mark = re.search(r'<w:bookmarkStart w:id="(\d+)" w:name="_ptx_0"/>', text)
                    check(mark, name)
                    if case == 'missing':
                        end = text.index('<w:bookmarkEnd w:id="' + mark[1] + '"/>', mark.end())
                        text = text[:mark.start()] + text[text.index('/>', end) + 2:]
                    elif case == 'outside':
                        extra = '<w:r><w:rPr><w:vanish/></w:rPr><w:t>Outside</w:t></w:r>'
                        text = text[:mark.start()] + extra + text[mark.start():]
                check(part != text.encode(), case, path)
                part = text.encode()
            dest.writestr(ZipInfo(name), part, compress_type=ZIP_DEFLATED)
    return out.getvalue()


def cases(inputs, saved):
    for group, (js, rust) in enumerate(zip(inputs[::2], inputs[1::2], strict=True)):
        requests = [json.loads(row) for row in (js/'requests').read_text().splitlines()]
        check(len(requests) == [50, 64][group], 'incomplete producer')
        for req in requests:
            key = req['id']
            for writer, folder in [('original', js), ('direct', rust)]:
                choices = list(CHANGES) if key in HIDDEN else ['idle']
                if key == 'hidden-formatted':
                    choices.extend(('reveal', 'partial', 'italic', 'missing', 'outside'))
                for case in choices:
                    yield f'{writer}-{key}-{case}', req['chapters'], folder/(key+'.docx'), case
                if saved and key in HIDDEN:
                    for case in CHANGES:
                        yield f'saved-{writer}-{key}-{case}', req['chapters'], saved/writer/(key+'.docx'), case


def prepare(args):
    args.folder.mkdir()
    with (args.folder/'requests').open('x') as out:
        for key, chapters, path, case in cases(args.prepare, args.saved):
            package = vary(path, case)
            check(package, key)
            (args.folder/(key+'.docx')).write_bytes(package)
            print(json.dumps(dict(id=key, chapters=chapters)), file=out)


def answer(markdown, case):
    if case == 'italic':
        return markdown.replace(TITLE, '*First light*', 1)
    for old, new in CHANGES.get(case, []):
        markdown = markdown.replace(old, new, 1)
    return markdown


def compare(args):
    d = args.folder
    inputs = {r['id']: r['chapters'] for r in map(json.loads, (d/'requests').read_text().splitlines())}
    check(len(inputs) == (346 if args.saved else 286), 'incomplete recordings', len(inputs))
    hosts = ('wasm', 'native', 'direct', 'bare')
    data, times = {}, {}
    for h in hosts:
        lines = (d/(h+'.jsonl')).read_text().splitlines()
        data[h] = {r['id']: r for r in map(json.loads, lines)}
        check(len(lines) == len(inputs) and data[h].keys() == inputs.keys(), h)
        times[h] = {}
    files, reports, bad, differences = {}, {}, {}, []
    for key, chapters in sorted(inputs.items()):
        case = key.rsplit('-', 1)[1]
        source = chapters[0]['markdown']
        expected = answer(source, case)
        path = d/(key+'.docx')
        a, b, c, e = [data[h][key]['result'] for h in hosts]
        check(a == b and c == e, 'host pair', key)
        if a != c:
            differences.append(key)
        for group, result in [('js', a), ('rust', c)]:
            if 'error' in result:
                bad.setdefault(key, []).append(group + '-refused')
                continue
            if result['markdown'] != expected or result['changed'] != (expected != source):
                bad.setdefault(key, []).append(group + '-source')
            if bool(result['edits']) != (expected != source) or any(t['status'] != 'applied' for t in result['edits']):
                bad.setdefault(key, []).append(group + '-edits')
            findings = ['docxLostBookmarks'] if group == 'rust' and case == 'missing' else []
            if result['diagnostics'] != findings:
                bad.setdefault(key, []).append(group + '-diagnostics')
        files[key] = [digest(chapters), sha256(path.read_bytes()).hexdigest()]
        reports[key] = dict(js=a, rust=c) if key in bad or a != c else digest(a)
        if args.output:
            for h in hosts:
                row = data[h][key]
                check(len(row['ms']) == 3, 'timing', h, key)
                times[h][key] = {k:v for k,v in row.items() if k not in ('id', 'result')}
    evidence = dict(inputs=files, reports=reports, errors=bad, differences=differences)
    print(len(inputs), 'per host,', len(bad), 'unexpected returns,', len(differences), 'cross-reader differences')
    if args.before:
        old = json.loads(args.before.read_text())
        check(old['inputs'] == files, 'input changed')
        for key, result in old['reports'].items():
            if key not in old['errors']:
                check(result == reports[key], 'previously correct result changed', key)
    if args.require:
        check(not bad, list(bad))
        check(all(k.endswith('-missing') for k in differences), 'different reports', differences)
    if args.check:
        old = json.loads(args.check.read_text())
        # Office may change document identifiers or timestamps on each save.
        # Originals must match, every chapter and review must still match.
        for key, value in files.items():
            previous = old['inputs'][key]
            check(previous == value or key.startswith('saved-') and previous[0] == value[0], 'package', key)
        check(all(old[k] == v for k,v in evidence.items() if k != 'inputs'), 'results')
    if args.output:
        with args.output.open('x') as out:
            json.dump(dict(evidence, unit='ms', warmups=5, samples=101, percentiles=[50,95,99],
                           timings=times), out, ensure_ascii=False, separators=(',', ':'))
            out.write('\n')


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('folder', type=Path)
    parser.add_argument('--prepare', type=Path, nargs=4)
    for opt in ('saved', 'check', 'output', 'before'):
        parser.add_argument('--' + opt, type=Path)
    parser.add_argument('--require', action='store_true')
    args = parser.parse_args()
    if args.prepare:
        prepare(args)
    else:
        compare(args)
