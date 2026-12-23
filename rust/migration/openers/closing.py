"""Audit statement closing lines, marks, source intervals and nearby content."""
from statement_pages import channels as layout, check, main


def channels(state):
    fields = layout(state)
    check(len(state['tips']) == len(fields['text']), 'line detail missing')
    marked = [(i, tip) for i, tip in enumerate(state['tips']) if tip]
    fields['closing'] = [(i, t[0]) for i, t in marked]
    fields['origins'] = [(i, t[1]) for i, t in marked]
    fields['advances'] = [(i, t[2]) for i, t in marked]
    fields['slants'] = [(i, t[3]) for i, t in marked]
    return fields


def coverage(key, host, direct, totals):
    for name, state in [('original', host), ('direct', direct)]:
        lines = [l for r in state['rows'] for l in r['lines']]
        for l, tip in zip(lines, state['tips'], strict=True):
            if not tip:
                continue
            token, x, width, _ = tip
            check(l['text'].endswith(token), (key, l, tip))
            totals[name + 'Tips'] += 1
            totals[name + 'Squares'] += int(token == '\ufffc')
            totals[name + 'Isolated'] += int(l['text'] == token)
            totals[name + 'AtLineEnd'] += int(x + width == l['frame']['x'] + l['frame']['width'])
    for a, b in zip(host['tips'], direct['tips']):
        if a and a == b:
            totals['sameTips'] += 1


if __name__ == '__main__':
    main('closing', 63, channels, coverage, __doc__)
