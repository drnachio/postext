"""Compare notes carried past a cut without shortening a placed group."""
from column_notes import channels, coverage as notes
from statement_pages import check, main


def intersects(line, area):
    def end(v, start, size):
        return v[start] + v[size]
    return (end(line, 'x', 'width') > area['x'] + .01
            and end(area, 'x', 'width') > line['x'] + .01
            and end(line, 'y', 'height') > area['y'] + .01
            and end(area, 'y', 'height') > line['y'] + .01)


def coverage(key, host, direct, totals):
    notes(key, host, direct, totals)
    for name, state in [('reference', host), ('direct', direct)]:
        for note in state['notes']:
            first = next(r for r in state['rows'] if r['index'] == note['index'])
            if (note['page'], note['column']) != (first['page'], first['column']):
                totals[name + 'Carried'] += 1
        for page, _, area, _ in state['areas']:
            if any(intersects(l['frame'], area) for r in state['rows'] if r['page'] == page for l in r['lines']):
                totals[name + 'Overlaps'] += 1


def verify(result):
    c = result['coverage']
    check(c['referenceNotes'] == c['directNotes'] == 384, c)
    check(c.get('directWrongIndex', 0) == c.get('referenceWrongIndex', 0) == 0, c)
    check(c.get('directOverlaps', 0) == 0, c)
    check(c.get('direct/float-convergence', 0) == 0, c)
    check(result['equal']['citers'] == result['equal']['anchors'] == 192, 'caller')
    for phase in ('open', 'edit'):
        check('carry/single/191/cut/' + phase not in result['different'], phase)


if __name__ == '__main__':
    main('carry', 96, channels, coverage, __doc__, verify)
