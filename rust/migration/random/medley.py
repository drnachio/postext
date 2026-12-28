"""Decision 478: notes, figures, tables, citations, readings, boxes and a part in one document. A kind of `documents.py`."""

WORKS = ''':::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
- id: bob
  type: book
  title: Iron
  author: [{family: Bob, given: Tom}]
  issued: {year: 2021}
- id: cam
  type: article-journal
  title: On sand
  author: [{family: Cam, given: Eve}, {family: Bob, given: Tom}]
  issued: {year: 2019}
:::'''


def medley(c):
    cite = lambda: c.pick('[@ann]', '[@bob, p. 3]', '[@cam; @ann]', '@bob')

    def caption():
        words = c.words(2, 8)
        return words + (' ' + cite() if c.chance(.45) else '')

    def place():
        return {k: v for k, v, p in (('position', c.pick('auto', 'top', 'bottom', 'here', 'paragraph'), .6), ('span', 'page', .15)) if c.chance(p)}
    objects = []
    for _ in range(c.int(1, 5)):
        objects.append(c.figure(place(), caption=caption()) if c.chance(.65) else c.table(c.int(2, 6), place()))
        resource = c.resources[-1]
        if resource['kind'] == 'table' and c.chance(.8):
            resource['caption'] = caption()
        if c.chance(.3):
            resource['note'] = caption()
    name = lambda: f':ref{{id="{c.pick(*objects)}"}}'

    def reading():
        base = c.pick('sand', '*sand* bank', 'wide **mouth**', 'ab', '`x y`', 'mouth of the *sea*', name(), 'x^2^', '~~old~~')
        words = c.pick('one', 'a b', 'a|b', 'one two')
        return f'{{{base}|{words}}}' if c.chance(.6) else f':ruby[{base}]{{rt="{words}"}}'

    def sentence():
        pieces = [c.words(1, 18)]
        for _ in range(c.int(0, 3)):
            pieces.append(c.pick(lambda: c.words(1, 18), name, cite, reading)())
        return ' '.join(pieces) + '.'
    ids = []

    def note():
        c.notes += 1
        ids.append(f'n{c.notes}')
        inside = f'[^{c.pick(*ids)}]' if c.chance(.08) else ''
        definition = f'[^n{c.notes}]: See {sentence()}{inside}'
        again = f' Again[^{c.pick(*ids)}].' if c.chance(.15) else ''
        call = f'{c.words(3, 60)}[^n{c.notes}] {c.words(1, 9)}.{again}'
        return f'{call}\n\n{definition}' if c.chance(.6) else f'{definition}\n\n{call}'

    def own():
        words = f' caption="{caption()}"' if c.chance(.7) else ''
        below = f' note="{caption()}"' if c.chance(.4) else ''
        return f':::figure{{resource="{c.pick(*objects)}"{words}{below} alt="Hills"}}\n:::'
    box = lambda: f':::callout{{type="note"}}\n{sentence()}\n:::'
    put = lambda: c.put(c.pick(*objects))
    body = [c.pick(c.par, sentence, sentence, note, note, note, c.head, c.items, own, box, put)() for _ in range(c.int(3, 11))] + [note()]
    if c.chance(.35):
        body.insert(c.int(0, len(body)), c.part(sentence() if c.chance(.5) else ''))
    more = {}
    if c.chance(.75):
        align = {'chapterEndAlign': 'text'} if c.chance(.2) else {}
        more['footnotes'] = {'placement': 'chapterEnd', **align, **({'numbering': 'document'} if c.chance(.2) else {})}
    more['citations'] = {'style': c.pick('apa', 'ieee', 'chicago-notes-bibliography' if c.chance(.4) else 'apa')}
    if c.chance(.3):
        more['parts'] = {'page': False}
    return [WORKS] + body, c.sheet(layout=c.pick('single', 'double', 'double', 'oneAndHalf'), **more)
