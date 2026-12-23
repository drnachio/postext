"""What reached paper and what survived a second Word save are separate checks."""
from argparse import ArgumentParser
import json
from pathlib import Path
import fitz

from box_returns import same_map
from exchange import check, digest
from figure_fields import fingerprint
from proof_fit import CASES, FILES
from proof_office import reviews


def printout(path):
    with fitz.open(path) as book:
        letters = []
        for p in book:
            for block in p.get_text('rawdict')['blocks']:
                for line in block.get('lines', []):
                    for span in line['spans']:
                        for char in span['chars']:
                            if char['c'].isspace():
                                continue
                            x, y = char['origin']
                            letters.append([char['c'], p.number, round(x, 4), round(y, 4), span['font']])
        check(letters, path)
        text = ''.join(v[0] for v in letters)
        return dict(pages=len(book), text=text, faces=sorted(set(v[-1] for v in letters)),
                    start=next((v[1:4] for v in letters if v[0] == 'L'), None),
                    visibleX=[v[1:4] for v in letters if v[0] == 'x'],
                    positions=fingerprint(letters))


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--office', required=True)
    for k in ('check','output','reviews','originals','before'):
        parser.add_argument('--'+k, type=Path)
    args = parser.parse_args()
    roots = {kind: args.folder / kind for kind in ('in','docx','pdf')}
    results = dict(office=args.office, pymupdf=fitz.VersionBind, inputs={}, printed={})
    trials = []
    before = json.loads(args.before.read_text()) if args.before else None
    for host in ('wasm', 'direct'):
        for file in FILES:
            row = {}
            packages = {}
            for case in CASES:
                key = f'{host}-{case}-{Path(file).stem}'
                src = roots['in'] / (key + '.docx')
                saved = roots['docx'] / (key + '.docx')
                same_map(src, saved)
                packages[case] = digest(src.read_bytes())
                trials.append((key,case,src,saved))
                row[case] = printout(roots['pdf'] / (key + '.pdf'))
            label = host + '-' + Path(file).stem
            results['inputs'][label] = fingerprint(packages)
            results['printed'][label] = row
            print(label, '//'.join(row[k]['text'] for k in ('header','wrapped','ascii')))
            if before:
                old = before['printed'][label]
                changed = [k for k in row if row[k] != old[k]]
                print('printed changes', changed)
                for k in changed:
                    check(row[k]['pages'] == old[k]['pages'], label, k, 'page count')
                    if k != 'rightToLeft':
                        check(row[k]['start'] == old[k]['start'], label, k, 'lead moved')
                    else:
                        # The RTL first glyph of this Latin string is its leftmost.
                        # The package check verifies the right edge instead.
                        check(row[k]['start'][2] == old[k]['start'][2], label, k, 'RTL baseline moved')
    if before:
        # In this controlled pair, the embedded page is a text oracle.
        # It never uses the unlicensed aliases as new embedded fonts.
        printed = results['printed']
        for variant in ('facsimile','embedded'):
            for case in CASES:
                js = printed['wasm-' + variant][case]
                native = printed['direct-' + variant][case]
                check(js['text'] == native['text'], variant, case, 'printed text')
                if case == 'rightToLeft':
                    check(native['start'] == js['start'] and native['start'][1] > 300,
                          variant, case, 'misaligned title')
        for label in ('wasm-embedded','direct-embedded'):
            for case in CASES:
                check(printed[label][case]['text'] == before['printed'][label][case]['text'],
                      label, case, 'embedded text changed')
        for case in CASES:
            if case not in ('wrapped','ascii','plain','break'):
                check(printed['wasm-facsimile'][case]['text'] == printed['wasm-embedded'][case]['text'],
                      case, 'substitution hid text')
    if args.reviews:
        reviews(args.reviews, [(k,c,y) for k,c,_,y in trials], CASES)
    if args.originals:
        reviews(args.originals, [(k,c,x) for k,c,x,_ in trials], CASES)
    if args.check:
        check(results == json.loads(args.check.read_text()), 'printout changed')
    if args.output:
        with args.output.open('x') as out:
            print(json.dumps(results,indent=2,ensure_ascii=False),file=out)


if __name__ == '__main__':
    main()
