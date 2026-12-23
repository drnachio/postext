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


if __name__ == '__main__':
    main('emphasis', 66, channels, coverage, __doc__)
