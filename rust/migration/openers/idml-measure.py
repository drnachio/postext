"""Verify paragraph and line measures inside the two actual editable packages."""
from argparse import ArgumentParser
from pathlib import Path
import json
import sys
from zipfile import ZipFile
from xml.etree import ElementTree as ET

from exchange import check, digest, text

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'idml'))
from indents import unchanged_parts


def project(path):
    with ZipFile(path) as package:
        parts = [ET.fromstring(package.read(k)) for k in package.namelist() if k.endswith('.xml')]
    items = [e for root in parts for e in root.iter()]

    def found(tag):
        return [e for e in items if e.tag == tag]

    frames = found('TextFrame')
    stories = found('Story')
    labels = {s.get('Self'): text(s, 'Content') for s in stories}
    ids = {frame.get('Self'): i for i, frame in enumerate(frames)}
    check(len(labels) == 4 and len(frames) == len(ids) == 5, 'story or frame count')
    ids['n'] = None
    thread = [[labels[f.get('ParentStory')], ids[f.get('PreviousTextFrame')], ids[f.get('NextTextFrame')]]
              for f in frames]
    # Preserve the ranges and all properties of each paragraph including
    # local overrides. A contiguous link may combine character ranges.
    content = [[n.text or '', c.attrib] for c in found('CharacterStyleRange') for n in c if n.tag == 'Content']
    styles = {s.get('Name'): dict(attributes=s.attrib, properties=[[e.tag, e.text] for e in s.iter() if e.text])
              for s in found('ParagraphStyle')}
    return dict(sha256=digest(path.read_bytes()), paragraphs=styles, ranges=[e.attrib for e in found('ParagraphStyleRange')],
                runs=content, threading=thread, frames=[e.attrib for e in found('TextFramePreference')],
                colors={e.get('Self'): [e.get('Space'), e.get('ColorValue')] for e in found('Color')},
                fonts=[e.attrib for e in found('Font')])


def compare(original, native):
    changed = {}
    for field in ('paragraphs', 'ranges'):
        first, second = original[field], native[field]
        if field == 'paragraphs':
            check(first.keys() == second.keys(), 'style inventory')
            pairs = [(key, value['attributes'], second[key]['attributes']) for key, value in first.items()]
            check(all(first[k]['properties'] == second[k]['properties'] for k in first), 'font families and leading')
        else:
            pairs = [(k, a, b) for k, (a, b) in enumerate(zip(first, second, strict=True))]
        for name, a, b in pairs:
            for prop in sorted(a.keys() | b.keys()):
                if a.get(prop) != b.get(prop):
                    changed[f'{name}.{prop}'] = [a.get(prop), b.get(prop)]
    for key in ('runs', 'threading', 'frames'):
        check(original[key] == native[key], key)
    check(sorted(original['colors'].values()) == sorted(native['colors'].values()), 'color values')
    check([f['Name'] for f in original['fonts']] == ['EB Garamond Regular', 'EB Garamond Bold'], 'requested names')
    check([f['Name'] for f in native['fonts']] == ['EB Garamond Regular'], 'registered name')
    return changed


def audit(args):
    check(not args.previous or args.before and args.require, 'use --previous with --before and --require')
    groups = {}
    for who, folder in [('original', args.hosts / 'wasm'), ('addon', args.hosts / 'native'),
                        ('direct', args.direct), ('module', args.bare)]:
        groups[who] = {span: project(folder / span / 'book.idml') for span in ('page', 'column')}
    check(groups['original'] == groups.pop('addon'), 'JS host pair')
    check(groups['direct'] == groups.pop('module'), 'Rust target pair')
    differences = {k: compare(groups['original'][k], groups['direct'][k]) for k in ('page', 'column')}
    check(differences['page'] == differences['column'], 'different body measures for each span')
    allowed = {'Heading 2.FontStyle': ['Bold', 'Regular'],
               'Heading 2.FillColor': ['Color/R=41 G=90 B=163', 'Color/Main Color']}
    indents = {'Body.RightIndent': [None, '83.7251'], 'Heading 2.RightIndent': [None, '133.4401'],
               '5.RightIndent': [None, '63.6721']}
    if args.before:
        old = json.loads(args.before.read_text())
        check(groups['original'] == old['original'], 'reference changed')
        check(old['differences']['page'] == old['differences']['column'] == allowed | indents, 'old indents')
        for k in ('page', 'column'):
            if args.previous:
                unchanged_parts(args.previous / k / 'book.idml', args.direct / k / 'book.idml',
                                old['direct'][k]['sha256'], (value for _, value in indents.values()))
            for key, prev in old['direct'][k].items():
                if key not in ('paragraphs', 'ranges', 'sha256'):
                    check(prev == groups['direct'][k][key], 'different native property', k, key)
    check(differences['page'] == (allowed if args.require else allowed | indents), differences)
    groups['differences'] = differences
    if args.check:
        check(groups == json.loads(args.check.read_text()), 'changed IDML measurements')
    if args.output:
        with args.output.open('x') as out:
            json.dump(groups, out, ensure_ascii=False, indent=2)
            out.write('\n')
    print(differences['page'])


if __name__ == '__main__':
    parser = ArgumentParser()
    for arg in ('hosts', 'direct', 'bare'):
        parser.add_argument(arg, type=Path)
    for arg in ('output', 'check', 'before', 'previous'):
        parser.add_argument('--' + arg, type=Path)
    parser.add_argument('--require', action='store_true')
    audit(parser.parse_args())
