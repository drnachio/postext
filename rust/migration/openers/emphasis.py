"""Verify paragraph font requests, paint, source, and actual selected faces."""
from statement_pages import channels as layout, check, main


def channels(state):
    fields = layout(state)
    faces = [face for line in state['lines'] for face in line['faces']]
    check(len(state['lines']) == len(fields['text']), 'line detail missing')
    fields['spelling'] = [f[0] for f in faces]
    fields['family'] = [f[1] for f in faces]
    fields['weight'] = [f[2] for f in faces]
    fields['slant'] = [f[3] for f in faces]
    fields['sizes'] = [f[4] for f in faces]
    fields['ink'] = [f[5] for f in faces]
    fields['rules'] = [(i, line['rules']) for i, line in enumerate(state['lines']) if line['rules']]
    return fields


def coverage(key, host, direct, totals):
    totals['scalars'] += sum(len(line['faces']) for line in host['lines'])
    totals['rules'] += sum(len(line['rules']) for line in host['lines'])
    if any('widths' in line for line in direct['lines']):
        for line in direct['lines']:
            if 'widths' in line:
                natural, physical, flow = line['widths']
                totals['reflectedLines'] += 1
                totals['physicalWidths'] += int(natural == physical)
                totals['logicalWidths'] += int(natural == flow)
    # Keep the original raw comparison, including the decimal values
    # stored in the hashes. Report each non-identical rule separately.
    if any(line['rules'] for line in direct['lines']):
        for before, after in zip(host['lines'], direct['lines'], strict=True):
            for a, b in zip(before['rules'], after['rules'], strict=True):
                check(a[4] == b[4] and len(a) == len(b) == 5, (key, a, b))
                totals['placedRules'] += 1
                totals['identicalRules'] += int(a == b)
                for i, field in enumerate(('origin', 'offset', 'length', 'weight')):
                    error = abs(a[i] - b[i])
                    if error:
                        totals[field + 'Differences'] += 1
                        totals['largestRuleError'] = max(error, totals['largestRuleError'])
    for line in direct['lines']:
        for face, chosen in zip(line['faces'], line['selected'], strict=True):
            totals['shapedScalars'] += 1
            if face[2:4] != chosen:
                if key == 'emphasis/semi':
                    check(face[1:4] == ['Open Sans', 600, True] and chosen == [700, True], (key, face, chosen))
                    totals['missingSemiboldItalic'] += 1
                else:
                    check(face[1].endswith(' Arabic') and face[2:4] == [400, True] and chosen == [400, False],
                          (key, face, chosen))
                    totals['missingArabicItalic'] += 1


def verify(result):
    coverage = result['coverage']
    check(coverage['rules'] == coverage['placedRules'] == 51, coverage)
    check(coverage.get('largestRuleError', 0) <= 1e-12, coverage)
    check(coverage['reflectedLines'] == coverage['physicalWidths'] == coverage['logicalWidths'] == 16, coverage)
    check(not coverage.get('missingArabicItalic'), coverage)
    check(all(issues == ['rules'] for issues in result['different'].values()), result['different'])


if __name__ == '__main__':
    main('emphasis', 66, channels, coverage, __doc__, verify)
