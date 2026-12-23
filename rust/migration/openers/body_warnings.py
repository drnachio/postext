"""Verify the body warning against the print study and unchanged archives."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re

from bidi_pages import CASES, FILES, check
from proof_cost import balance
import word_tabs

RISK = 'unfitted-body-lines'
CANDIDATES = {
    'many', 'hanging', 'startWrap', 'startHang', 'endWrap', 'endHang',
    'centredWrap', 'centredHang', 'continued', 'columns', 'bullet',
    'longArabic', 'longHebrew', 'leftHanging',
}
RESULTS = Path(__file__).parents[1] / 'results' / 'word'


def expected_prints():
    study = json.loads((RESULTS/'body-substitution.json').read_text())['results']
    check(study.keys() == CANDIDATES | {'hardBreak'}, 'print controls changed')
    clipped = {case for case, metrics in study.items() if metrics['original']['missing']}
    check(len(clipped) == 11 and clipped <= CANDIDATES, clipped)
    check(all(not s['embedded']['missing'] for s in study.values()), 'embedded control clipped')
    print(len(clipped), 'incomplete prints,', len(CANDIDATES), 'at risk without embedding')


def verify(folder):
    expected_prints()
    for host in ('wasm', 'native'):
        rows = json.loads((folder/host/'report.json').read_text())['results']
        warnings = {(r['span'], r['file']): r['warnings'] for r in rows}
        check(len(rows) == len(warnings) == len(CASES)*len(FILES), host)
        for case in CASES:
            for file in FILES:
                risk = file == FILES[0] and case in CANDIDATES
                expected = ['vertical-text'] if case == 'vertical' else [RISK] if risk else []
                check(warnings[case, file] == expected, host, case, file, warnings[case, file])
    for case in CASES:
        for file in FILES:
            risk = file == FILES[0] and case in CANDIDATES
            native, bare = [(folder/h/case/(file+'.log')).read_text() for h in ('direct', 'directw')]
            check(native == bare, case, file, 'different diagnostics')
            if risk:
                check(re.findall(r'code: "([^"]+)"', native) == [RISK], case, native)
                check('severity: Warning' in native and 'page: Some(0)' in native, case)
                check('source: Some(SourceRange { chapter: 0' in native, case)
                offsets = [int(n) for n in re.findall(r'utf16: (\d+)', native)]
                length = len(CASES[case]['markdown'].encode('utf-16-le')) // 2
                check(len(offsets) == 2 and 0 <= offsets[0] < offsets[1] <= length, case, offsets, length)
            else:
                check(native == '[]', case, file, native)
    print('All four hosts agree on the warning for', len(CASES)*len(FILES), 'files each.')


def related(paths):
    # Include the 1.x writer, the two weights of the prefix case, and
    # documents where every letter is present despite the print risk.
    prefix = 'unfitted-line-prefix'
    regular = {k: prefix for k in ('ascii', 'break', 'plain', 'wrapped')}
    regular['narrow'] = RISK
    counts = (42, 42, 129, 105)
    cohorts = (regular, dict.fromkeys(regular, RISK),
               {'narrow': RISK, 'wrapped': prefix}, {'runWide': RISK})
    for folder, count, cohort in zip(paths, counts, cohorts, strict=True):
        expected = {(case, FILES[0]): [code] for case, code in cohort.items()}
        for host in ('wasm', 'native', 'direct', 'directw'):
            base = folder/host
            rows = json.loads((base/'report.json').read_text())['results']
            check(len(rows) == count == len({(r['span'], r['file']) for r in rows}), base)
            actual = {}
            for row in rows:
                name = (row['span'], row['file'])
                if host.startswith('direct'):
                    text = (base/name[0]/(name[1]+'.log')).read_text()
                    codes = re.findall(r'code: "([^"]+)"', text)
                else:
                    codes = row['warnings']
                notices = [c for c in codes if c.startswith('unfitted-')]
                if notices:
                    actual[name] = notices
            check(actual == expected, base, actual)
    print(sum(counts), 'adjacent documents per host, all expected warnings')


def alternate(root, reference):
    # This advisory must not change any export. Verify both cohorts
    # against the same byte-for-byte reference for their target.
    files = dict(direct=reference/'direct', bare=reference/'directw',
                 wasm=reference/'wasm', native=reference/'native')
    return balance(root, dict(A=files, B=files), word_tabs.CASES, word_tabs.FILES, 'ABBA'*3)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--related', type=Path, nargs=4, metavar=('REGULAR', 'BOLD', 'PROOFS', 'TABS'))
    parser.add_argument('--paired', type=Path, nargs=2, metavar=('RUNS', 'TABS'))
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.output and not args.paired:
        parser.error('--output requires --paired')
    verify(args.folder)
    if args.related:
        related(args.related)
    if args.paired:
        summary = alternate(*args.paired)
        if args.output:
            with args.output.open('x') as out:
                print(json.dumps(summary, indent=2), file=out)
