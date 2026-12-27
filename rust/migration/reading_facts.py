"""What an HTML page or an EPUB says, as lines of text by subject (#2791).

export-diff.py reads both files of a book with `pair`. Each line begins
with its subject:

  meta, heads      metadata of the package; language, direction and title
  spine, navhead   order of the files and titles of the lists
  nav ..., ncx     contents, landmarks, pages, figures: name and target
  text, space      words of each block, without and with their spaces
  struct, inline   blocks, lists, tables and heads; emphasis, code, ruby
  links            name and what stands at the target
  pages, pagepos   numbers of the printed pages and the words after them
  alts, math       names of pictures and formulas
  langs, dirs      passages in another language or direction
  order, chars     words of a printed page as they stand, and its letters
  hidden           what only one side hides from a screen reader
  svgs             drawings without a name that a screen reader can meet

The drawn layer of a printed page (class art) says nothing. A subject
with the same lines in another order says so once, as sequence.
"""
import collections, io, os, posixpath, re, sys, threading, urllib.parse, zipfile
from html.parser import HTMLParser

sys.setrecursionlimit(20000)
LOCK = threading.Lock()
VOID = {'img', 'br', 'hr', 'meta', 'link', 'input', 'source', 'track', 'wbr', 'col'}
BLOCK = {'section', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'p', 'li', 'ol', 'ul', 'table', 'thead', 'tbody', 'tfoot', 'tr', 'td', 'th', 'caption', 'figure', 'figcaption', 'blockquote', 'aside', 'div', 'nav', 'hr', 'dl', 'dt', 'dd', 'pre', 'details', 'summary', 'header', 'footer', 'article', 'main', 'form', 'fieldset', 'legend', 'body'}

class N:
    __slots__ = ('t', 'a', 'c', 'p')

    def __init__(s, t, a, p):
        s.t, s.a, s.c, s.p = (t, a, [], p)

class B(HTMLParser):
    def __init__(s):
        super().__init__(convert_charrefs=True)
        s.r = s.n = N('#', {}, None)
    def add(s, t, a):
        n = N(t, {k: v or '' for k, v in a}, s.n)
        s.n.c.append(n)
        return n
    def handle_starttag(s, t, a):
        n = s.add(t, a)
        if t not in VOID:
            s.n = n
    def handle_startendtag(s, t, a):
        s.add(t, a)
    def handle_endtag(s, t):
        n = s.n
        while n and n.t != t:
            n = n.p
        if n and n.p:
            s.n = n.p
    def handle_data(s, d):
        s.n.c.append(d)

def parse(t):
    b = B()
    b.feed(t)
    return b.r

def package(t):
    global VOID
    old = VOID
    VOID = set()
    try:
        return parse(t)
    finally:
        VOID = old

def way(d):
    return d.replace('ltr', '')

def walk(n):
    yield n
    for c in n.c:
        if isinstance(c, N):
            yield from walk(c)
SKIP = {'script', 'style', 'head', 'title', 'template'}

def cls(n):
    return n.a.get('class', '').split()

def skip(n):
    return n.t in SKIP or 'art' in cls(n) or 'pt-key' in cls(n)

def text(n, limit=None):
    out = []
    if 'pt-conum' in cls(n):
        return ''

    def go(n):
        for c in n.c:
            if isinstance(c, str):
                out.append(c)
            elif c.t == 'br':
                out.append(' ')
            elif c.t == 'rt' or c.t == 'rp':
                pass
            elif c.t in ('annotation', 'annotation-xml') or skip(c):
                pass
            elif c.t == 'svg' or 'pt-conum' in cls(c):
                pass
            else:
                if c.t in BLOCK:
                    out.append(' ')
                go(c)
                if c.t in BLOCK:
                    out.append(' ')
    go(n)
    return sq(''.join(out))

def sq(t):
    return re.sub('\\s+', ' ', t.replace('\xad', '').replace('\u200b', '').replace('\u2060', '')).strip()

def tight(t):
    return re.sub('[\\s\\u00ad\\u200b-\\u200f\\u2060-\\u2069\\ufeff\\-\\u2010\\u0640]+', '', t)

def kind(n):
    if n.t == 'div' or (n.t == 'aside' and n.a.get('role') == 'note'):
        return {'div': 'p', 'aside': 'aside'}[n.t]
    r = ' '.join((x for x in (n.a.get('epub:type', ''), n.a.get('role', '')) if x))
    return n.t + (f'[{r}]' if r else '')

def ispage(n):
    return 'pagebreak' in n.a.get('epub:type', '') or n.a.get('role') == 'doc-pagebreak'

class Doc:

    def __init__(s, href, t):
        s.href = href
        s.root = parse(t)
        s.ids = {}
        s.order = [n for n in walk(s.root)]
        for i, n in enumerate(s.order):
            if n.a.get('id'):
                s.ids.setdefault(n.a['id'], i)

    def say(s, id):
        if not id:
            return 'start'
        if id not in s.ids:
            return 'MISSING'
        n = s.order[s.ids[id]]
        if ispage(n):
            return 'page ' + n.a.get('aria-label', '')
        x = text(n)
        if not x:
            m = n
            while m.p and (not x):
                m = m.p
                x = text(m)
            return tight(x)[:9]
        return tight(x)[:9]
PAGES = {}

def target(docs, base, h):
    if re.match('[a-z][a-z0-9+.-]*:', h, re.I) or h.startswith('//'):
        return h
    f, _, i = h.partition('#')
    f = posixpath.normpath(posixpath.join(posixpath.dirname(base), urllib.parse.unquote(f))) if f else base
    d = docs.get(f)
    if d is not None and f in PAGES:
        return f'page {PAGES[f] + 1}' + ('' if not i or urllib.parse.unquote(i) in d.ids else ' MISSING')
    return f'FILE? {h}' if d is None else d.say(urllib.parse.unquote(i))

def ups(n):
    while n.p:
        n = n.p
        yield n

def bare(t):
    return t.strip(' .,;:()[]')

def pageof(docs, base, h):
    if re.match('[a-z][a-z0-9+.-]*:', h, re.I):
        return ''
    f, _, i = h.partition('#')
    f = posixpath.normpath(posixpath.join(posixpath.dirname(base), urllib.parse.unquote(f))) if f else base
    d = docs.get(f)
    at = d and d.ids.get(urllib.parse.unquote(i))
    if at is None:
        return ''
    if not hasattr(d, 'marks'):
        d.marks = [(k, n.a.get('aria-label', '')) for k, n in enumerate(d.order) if ispage(n)]
    n = d.order[at]
    end = at + sum((1 for _ in walk(n)))
    last = ''
    inside = []
    for k, l in d.marks:
        if k <= at:
            last = l
        elif k < end:
            inside.append(l)
    return '/'.join([last] + inside)

def flow(docs, d, F):
    """The facts of a text that flows."""
    add = lambda k, v: F.setdefault(k, []).append(v)
    buf = []
    stack = ['']
    G = F.setdefault('#', {})

    def gather(k, t, v):
        G[k, t] = G.get((k, t), '') + v

    def up_langs(c):
        for x in ups(c):
            l = x.a.get('xml:lang') or x.a.get('lang')
            if l:
                return [l]
        return []

    def flush():
        t = sq(''.join(buf))
        buf.clear()
        if t:
            add('space', t)
            add('text', tight(t).lower())
            add('struct', f'{stack[-1]} | {tight(t)[:60].lower()}')

    def go(n, lang):
        for c in n.c:
            if isinstance(c, str):
                buf.append(c)
                continue
            if skip(c):
                continue
            if 'pt-ex-slot' in cls(c):
                add('controls', 'slot')
                continue
            if c.a.get('aria-hidden') == 'true' and c.t != 'svg':
                t = tight(text(c))
                if t:
                    add('hidden', t.strip('()')[:60])
                continue
            if ispage(c):
                add('pages', c.a.get('aria-label', ''))
                add('pagepos', c.a.get('aria-label', '') + ' before ' + after(c))
                continue
            l = c.a.get('xml:lang') or c.a.get('lang')
            if l and l != lang and (l not in up_langs(c)):
                gather('langs', l, tight(text(c)))
            w = c.a.get('dir') or (c.t == 'bdi' and (m := re.search('[A-Za-z\\u0590-\\u08ff]', text(c))) and ('ltr' if m[0] < '\u0590' else 'rtl'))
            up = next((x.a['dir'] for x in ups(c) if x.a.get('dir') in ('ltr', 'rtl')), 'ltr')
            if w in ('ltr', 'rtl') and w != up:
                add('dirs', f'{w} {tight(text(c))[:40]}')
            r = c.a.get('role') or c.a.get('epub:type')
            if r and (not c.t == 'svg') and (r not in ('note', 'figure', 'table', 'group', 'part', 'chapter', 'doc-part', 'doc-chapter')):
                r in ('none', 'img') or add('roles', f'{kind(c)} {text(c)[:40]}')
            if 'pt-icon' in cls(c):
                add('alts', text(c).strip('[]'))
                continue
            if 'data-pt-field' in c.a and (not text(c)):
                ('fields', c.a.get('aria-label', ''))
                continue
            if c.t == 'img':
                add('alts' if c.a.get('alt') else 'decor', sq(c.a.get('alt', '')) or 'img')
                continue
            if c.a.get('role') == 'img' and c.a.get('aria-label') and (c.t != 'svg'):
                add('alts', sq(c.a['aria-label']))
                continue
            if 'pt-ex-drawing' in cls(c):
                flush()
                buf.append(' '.join((''.join((y for y in x.c if isinstance(y, str))) for x in walk(c) if x.t == 'text')))
                stack.append('p')
                flush()
                stack.pop()
                continue
            if c.t == 'svg':
                c.a.get('aria-label') and (not any(('pt-score' in cls(x) for x in ups(c)))) and add('alts', sq(c.a['aria-label']))
                continue
            if c.t == 'math':
                add('math', c.a.get('alttext', '') + ' ' + tight(text(c))[:80])
                buf.append('⟦math⟧')
                continue
            if c.t == 'a' and 'href' in c.a:
                add('links', f"{bare(text(c)[:50] or c.a.get('aria-label', '') or ' '.join((x.a.get('alt', '') for x in walk(c))))} -> {target(docs, d.href, c.a['href'])} @{pageof(docs, d.href, c.a['href'])}")
            if c.t in ('em', 'strong', 'i', 'b', 'sup', 'sub', 'code', 's', 'u', 'del', 'ins', 'cite', 'ruby', 'small', 'mark', 'q', 'kbd', 'abbr'):
                any((x.t == c.t for x in ups(c))) or gather('inline', {'b': 'strong', 'i': 'em', 'del': 's'}.get(c.t, c.t), tight(text(c)))
                if c.t == 'ruby':
                    F.setdefault('ruby', []).extend((text(x) for x in walk(c) if x.t == 'rt'))
            if c.t in ('input', 'select', 'button', 'textarea'):
                add('controls', f"{c.t} {c.a.get('type', '')} {c.a.get('aria-label', '')}")
            if c.t in ('video', 'audio', 'iframe'):
                add('media', f"{c.t} {c.a.get('aria-label') or c.a.get('title', '')}")
            if c.t == 'br':
                buf.append(' ')
                continue
            if c.t in BLOCK and stack[-1].startswith('figcaption'):
                buf.append(' ')
                go(c, l or lang)
                buf.append(' ')
                continue
            if c.t == 'p' and 'pt-bayt' in cls(c):
                buf.append(' ')
                go(c, l or lang)
                buf.append(' ')
                continue
            if c.t in BLOCK:
                flush()
                stack.append(kind(c) + ''.join((f' {k}={c.a[k]}' for k in ('colspan', 'rowspan', 'scope', 'start', 'value') if k in c.a and k != 'start' and (not (k in ('colspan', 'rowspan') and c.a[k] == '1')))))
                if c.t in ('ol', 'ul', 'table', 'tr', 'aside', 'blockquote', 'dl', 'td', 'th') and c.a.get('role') != 'none' and ('pt-callout-__postext-span-embed' not in cls(c)):
                    add('struct', stack[-1])
                go(c, l or lang)
                flush()
                stack.pop()
            else:
                go(c, l or lang)

    def after(c):
        o = d.order
        i = o.index(c)
        m = c
        while m.p:
            p = m.p
            k = p.c.index(m)
            t = sq(''.join((x if isinstance(x, str) else text(x) for x in p.c[k + 1:])))
            if t:
                return t[:30]
            m = p
        return ''
    html = next((n for n in d.order if n.t == 'html'))
    body = next((n for n in d.order if n.t == 'body'))
    lang = html.a.get('xml:lang') or html.a.get('lang', '')
    ti = next((n for n in d.order if n.t == 'title'), None)
    add('heads', f"{lang} dir={way(html.a.get('dir', ''))} title={(sq(''.join((x for x in ti.c if isinstance(x, str)))) if ti else '')}")
    go(body, lang)
    flush()

def named(n):
    return ' '.join((x.a.get('alt') or x.a.get('aria-label', '') for x in walk(n) if x is not n))

def page(n, no, F, where, lang0):
    """The facts of a printed page."""
    add = lambda k, v: F.setdefault(k, []).append(v)
    words = []
    heads = []
    if n is None:
        return

    def go(n, lang):
        for c in n.c:
            if isinstance(c, str):
                words.append(c)
                continue
            if skip(c) or ispage(c):
                continue
            if 'pt-name' in cls(c):
                for x in walk(c):
                    x.a.get('role') == 'img' and add('alts', f"{no}: {sq(x.a.get('aria-label', ''))}")
                continue
            if c.a.get('role') == 'doc-backlink' or 'font-size:0;' in c.a.get('style', ''):
                continue
            l = c.a.get('xml:lang') or c.a.get('lang')
            if l and l.lower() != lang.lower():
                G = F.setdefault('#', {})
                G[f'{no}', l.lower()] = G.get((f'{no}', l.lower()), '') + tight(text(c)).lower()
            if c.t == 'img' or (c.a.get('role') == 'img' and c.t != 'svg' and ('pt-comic-sfx' not in cls(c))):
                a = c.a.get('alt') or c.a.get('aria-label') or ''
                if a:
                    add('alts', f'{no}: {sq(a)}')
                continue
            if c.t == 'svg':
                a = c.a.get('aria-label')
                if a:
                    add('alts', f'{no}: {sq(a)}')
                if c.a.get('role') != 'img':
                    add('svgs', 'svg')
                continue
            if c.t == 'math':
                add('math', f"{no}: {c.a.get('alttext', '')}")
                continue
            if c.t == 'a' and 'href' in c.a:
                add('links', f"{no}: {tight(c.a.get('aria-label') or text(c) or named(c))[:50]} -> {where(c.a['href'])}")
                text(c) or not c.a.get('aria-label') or (not c.a['href'].startswith('http')) or add('alts', f"{no}: {sq(c.a['aria-label'])}")
            if c.t in ('input', 'select', 'button', 'textarea'):
                add('controls', f"{no}: {c.t} {c.a.get('type', '')} {c.a.get('aria-label', '')}")
            if c.t in ('video', 'audio', 'iframe'):
                add('media', f"{no}: {c.t} {c.a.get('aria-label') or c.a.get('title', '')}")
            if c.t in ('video', 'audio', 'iframe'):
                continue
            if c.a.get('aria-hidden') == 'true':
                t = tight(text(c))
                if t:
                    add('hidden', f'{no}: {t.lower()}')
                continue
            words.append(' ')
            go(c, l or lang)
            words.append(' ')
    go(n, lang0)
    if 'alts' in F:
        F['alts'] = list(dict.fromkeys(F['alts']))
    t = tight(''.join(words))
    t = t.lower()
    add('order', f'{no}: {t}')
    add('chars', f"{no}: {''.join(sorted(t))}")

def nav(docs, base, n, bare=False):
    out = []

    def go(n, d):
        for c in n.c:
            if not isinstance(c, N):
                continue
            if c.t == 'li':
                a = next((x for x in c.c if isinstance(x, N) and x.t in ('a', 'span')), None)
                if a:
                    out.append(f"{'  ' * d}{a.a.get('epub:type', '')} {('' if bare else text(a))} -> {(target(docs, base, a.a['href']) if 'href' in a.a else '-')}")
                go(c, d + 1)
            else:
                go(c, d)
    go(n, 0)
    return out

def epub(data, fixed):
    F = {}
    z = zipfile.ZipFile(io.BytesIO(data))
    names = z.namelist()
    opf = next((n for n in names if n.endswith('.opf')))
    base = posixpath.dirname(opf)
    o = package(z.read(opf).decode())
    pk = next((n for n in walk(o) if n.t == 'package'))
    F['meta'] = [f"package lang={pk.a.get('xml:lang')} dir={way(pk.a.get('dir', ''))}"]
    md = next((n for n in walk(o) if n.t == 'metadata'))
    m = []
    ref = {n.a['id']: n.t for n in walk(md) if n.a.get('id')}
    val = {n.a['id']: text(n) for n in walk(md) if n.a.get('id')}
    for n in walk(md):
        if n is md:
            continue
        if n.t == 'meta':
            p = n.a.get('property') or n.a.get('name')
            if p == 'dcterms:modified':
                continue
            r = n.a.get('refines', '')[1:]
            m.append(f"{p}{(' of ' + ref.get(r, '?') + ' ' + val.get(r, '') if r else '')} = {n.a.get('content') or text(n)}")
        else:
            m.append(f'{n.t} = {text(n)}')
    F['meta'] += sorted(m)
    items = {n.a['id']: n for n in walk(o) if n.t == 'item'}
    docs = {n: Doc(n, z.read(n).decode()) for n in names if n.endswith('.xhtml')}
    sp = next((n for n in walk(o) if n.t == 'spine'))
    F['spine'] = [f"direction {sp.a.get('page-progression-direction', '')}"]
    order = []
    for r in walk(sp):
        if r.t != 'itemref':
            continue
        i = items[r.a['idref']]
        h = posixpath.join(base, i.a['href'])
        order.append(h)
        F['spine'].append(f"{('cover' if 'cover' in h else 'doc')} {r.a.get('linear', '')} {r.a.get('properties', '')} / {('' if fixed else i.a.get('properties', ''))}")
    PAGES.clear()
    if fixed:
        PAGES.update({h: i for i, h in enumerate((x for x in order if 'cover' not in x))})
    F['media-types'] = [f'{k} {v}' for k, v in sorted(collections.Counter((i.a['media-type'].replace('font/otf', 'font').replace('font/ttf', 'font') for i in items.values() if i.a['media-type'].startswith('image') and (not (fixed and 'svg' in i.a['media-type'])) or 'script' in i.a['media-type'] or i.a['media-type'].startswith('video'))).items())]
    nn = next((posixpath.join(base, i.a['href']) for i in items.values() if 'nav' in i.a.get('properties', '').split()))
    F['navhead'] = []
    for n in walk(docs[nn].root):
        if n.t == 'nav':
            k = n.a.get('epub:type', '?')
            F['nav ' + k] = nav(docs, nn, n, k == 'landmarks')
            F['navhead'].append(k + ' ' + '/'.join((text(x) for x in walk(n) if re.fullmatch('h[1-6]', x.t))))
    nx = next((posixpath.join(base, i.a['href']) for i in items.values() if 'ncx' in i.a['media-type']), None)
    if nx:
        t = z.read(nx).decode()
        r = package(t)
        F['ncx'] = [f"{text(next((x for x in walk(p) if x.t == 'text')))} -> {target(docs, nx, next((x for x in walk(p) if x.t == 'content')).a['src'])}" for p in walk(r) if p.t in ('navpoint', 'pagetarget')]
        F['ncx'].insert(0, 'title ' + text(next((x for x in walk(r) if x.t == 'doctitle'))))
    pg = {h: i for i, h in enumerate((x for x in order if 'cover' not in x))}
    for h in order:
        d = docs[h]
        if fixed:
            html = next((n for n in d.order if n.t == 'html'))
            body = next((n for n in d.order if n.t == 'body'))
            lang = html.a.get('xml:lang') or html.a.get('lang', '')
            vp = next((n.a['content'] for n in d.order if n.a.get('name') == 'viewport'), '')
            ti = next((n for n in d.order if n.t == 'title'))
            lab = next((n.a['data-page-label'] for n in d.order if 'data-page-label' in n.a), None)
            F.setdefault('heads', []).append(f"{lang} dir={way(html.a.get('dir', ''))} title={sq(''.join((x for x in ti.c if isinstance(x, str))))} {vp} label={lab}")

            def where(x, h=h):
                if re.match('[a-z][a-z0-9+.-]*:', x, re.I):
                    return x
                f, _, i = x.partition('#')
                f = posixpath.normpath(posixpath.join(posixpath.dirname(h), f)) if f else h
                return f"page {pg[f] + 1}{('' if not i or i in docs[f].ids else ' NOID')}" if f in pg else 'FILE? ' + x
            page(body, pg[h] + 1 if h in pg else 'cover', F, where, lang)
        else:
            flow(docs, d, F)
    if fixed:
        pagelangs(F)
    for (k, t), v in sorted(F.pop('#', {}).items()):
        F.setdefault(k, []).extend((f'{t}: ' + x for x in re.findall('.{1,60}', v)))
    return F

def pagelangs(F):
    F['langs'] = [f"{n}: {l} {''.join(sorted(v))}" for (n, l), v in sorted(F.pop('#', {}).items())]

def html(data):
    F = {}
    d = Doc('x', data.decode())
    h = next((n for n in d.order if n.t == 'html'))
    ti = next((n for n in d.order if n.t == 'title'))
    lang = h.a.get('lang', '')
    F['heads'] = [f"{lang.lower()} dir={way(h.a.get('dir', ''))} title={text(ti) or sq(''.join((x for x in ti.c if isinstance(x, str))))}"]
    pages = [n for n in d.order if n.t == 'div' and 'pt-page' in cls(n)]
    of = {}
    for i, p in enumerate(pages):
        for n in walk(p):
            if n.a.get('id'):
                of.setdefault(n.a['id'], i + 1)

    def where(x):
        if not x.startswith('#'):
            return x
        i = urllib.parse.unquote(x[1:])
        return f'page {of[i]}' if i in of else 'MISSING '
    for i, p in enumerate(pages):
        F['heads'].append(f"{p.a.get('lang', '').lower()} label={p.a.get('data-page-label')} n={p.a.get('data-page')}")
        page(p, i + 1, F, where, p.a.get('lang') or lang)
    pagelangs(F)
    return F

def level(a, b):
    """A link of 1.x to a page and one to the text on that page go to the same place."""
    if len(a) != len(b):
        return (a, b)
    b = list(b)
    for i, (x, y) in enumerate(zip(a, b)):
        m = re.search('-> page (\\S+) @', x)
        if m and x.split(' -> ')[0] == y.split(' -> ')[0] and (m[1] in y.rsplit('@', 1)[1].split('/')):
            b[i] = x
        elif x.rsplit('@', 1)[0] == y.rsplit('@', 1)[0]:
            b[i] = x
    return (a, b)

def unhide(a, c):
    """One side reads aloud what the other marks as decoration (numbers and signs of lists, running heads): taken out of the page of the one that reads it. Dots of leaders do not count."""

    def strip(a, c):
        h = collections.defaultdict(list)
        for l in c.get('hidden', []):
            n, _, t = l.partition(': ')
            h[n].append(t)
        for l in a.get('hidden', []):
            n, _, t = l.partition(': ')
            if t in h[n]:
                h[n].remove(t)
        o = []
        left = []
        own = {l.partition(': ')[0]: l.partition(': ')[2] for l in c.get('order', [])}
        for l in a.get('order', []):
            n, _, t = l.partition(': ')
            c0 = own.get(n, '')
            for w in sorted(h.pop(n, []), key=len, reverse=True):
                if w not in t:
                    if w.strip('.· …'):
                        left.append(f'{n}: {w}')
                    continue
                best = None
                i = t.find(w)
                k = 0
                while i >= 0 and k < 60:
                    u = t[:i] + t[i + len(w):]
                    p = len(os.path.commonprefix([u, c0]))
                    if best is None or p > best[0]:
                        best = (p, u)
                    i = t.find(w, i + 1)
                    k += 1
                t = best[1]
            o.append(f'{n}: {t}')
        return (o, left + [f'{n}: {w}' for n, v in h.items() for w in v if w.strip('.· …')])
    x, hc = strip(a, c)
    y, ha = strip(c, a)
    a['order'], c['order'], a['hidden'], c['hidden'] = (x, y, ha, hc)
    for d in (a, c):
        d['chars'] = [l.partition(': ')[0] + ': ' + ''.join(sorted(l.partition(': ')[2])) for l in d['order']]

def pair(old, new, kind):
    """The lines of both files. KIND is html, epub (printed pages) or epub-flow."""
    with LOCK:
        a, b = [html(x) if kind == 'html' else epub(x, kind == 'epub') for x in (old, new)]
    if kind == 'epub-flow':
        a['links'], b['links'] = level(a.get('links', []), b.get('links', []))
    else:
        unhide(a, b)
    out = [], []
    for f in dict.fromkeys([*a, *b]):
        x, y = a.get(f, []), b.get(f, [])
        if f not in ('order', 'chars') and x != y and sorted(x) == sorted(y):
            x, y = ['sequence of 1.x'], ['sequence of the native engine']
        for lines, side in zip(out, (x, y)):
            lines += [f'{f} | {x}' for x in side]
    return out
