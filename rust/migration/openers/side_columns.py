"""Audit physical slots, text, cuts and note ownership on unequal page columns."""
import sys
from box_cuts import coverage as basics
from closing_insets import channels
from statement_pages import check, main


def coverage(key, host, direct, totals):
    basics(key, host, direct, totals)
    _, name, role, kind = key.split('/')
    totals[role + 'Equal'] += host == direct
    totals[kind + 'Stories'] += 1
    totals[kind + 'Matched'] += host == direct
    for target, state in [('reference', host), ('direct', direct)]:
        check(not state['boxes'] and not state['objects'], key)
        pages, cols = state['pages'], state['columns']
        totals[target + 'Columns'] += len(cols)
        totals[target + 'Notes'] += len(state['notes'])
        totals[target + 'SecondaryRows'] += sum(r['column'] == 1 for r in state['rows'])
        if role == 'floats':
            check(all(r['column'] == 0 for r in state['rows']), (key, 'text in reserved column'))
        if target == 'reference':
            check(len(cols) == 2 * len(pages), (key, cols))
            for i, (p, c, frame, _) in enumerate(cols):
                check((p, c) == divmod(i, 2), (key, 'column order'))
                check(frame['width'] > 0 and frame['height'] > 0, (key, frame))
        for note in state['notes']:
            check(note['index'] == state['citers'][note['id']], key)


if __name__ == '__main__':
    if '--turns' in sys.argv:
        sys.argv.remove('--turns')
        main('turns', 128, channels, coverage, __doc__)
    else:
        main('side', 128, channels, coverage, __doc__)
