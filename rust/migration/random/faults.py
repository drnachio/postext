"""What no-loss.py counts on the pages of a tree."""
import re


def chapter(page, block):
    """1.x sets each chapter by itself, and its pages say which one they are
    of. The native engine says it in the name of the block."""
    named = re.match(r'block-(\d+)-\d', block.get('id', ''))
    return page['chapter'] if 'chapter' in page else int(named[1]) if named else 0


def texts(tree):
    """The blocks of the text in their order, with the page, the column and the
    chapter of each, and whether it crosses the page."""
    for page in tree['pages']:
        whole = page.get('contentArea', {}).get('width', 0)
        for n, column in enumerate(page['columns']):
            for block in column['blocks']:
                # 1.x gives some titles of a narrow column the width of the wide one.
                across = block['bbox']['width'] > whole - 1 > column['bbox']['width']
                yield block, (page['index'], n), chapter(page, block), across


def alone(tree):
    """The titles of a column that end it, with their text in a later one. The
    column beside a title across the page starts at the foot of the title, so
    text in it stands under the title."""
    found, flow = [], list(texts(tree))
    heads = {(page['index'], n): column['bbox']['y'] for page in tree['pages'] for n, column in enumerate(page['columns'])}
    foot = lambda box: box['y'] + box['height']
    for (block, place, own, across), (after, there, chapter, _) in zip(flow, flow[1:]):
        if block['type'] == 'heading' != after['type'] and place != there and own == chapter and not across:
            if place[0] == there[0] and block['bbox']['y'] == heads[place] and abs(foot(block['bbox']) - heads[there]) < .01:
                continue
            found.append(''.join(line['text'] for line in block['lines']))
    return found


def rows(page):
    """The place of each line and of each object on a page, and the words. A
    line that is too long for its column runs over its neighbour wherever it
    stands, so it counts as wide as the column."""
    blocks = [(b, column['bbox']) for column in page['columns'] for b in column['blocks']]
    areas = [area['bbox'] for area in page.get('footnoteAreas') or []]
    noted = lambda b: any(a['x'] - 1 <= b['x'] < a['x'] + a['width'] and a['y'] <= b['y'] + 1 and b['y'] < a['y'] + a['height'] for a in areas)
    # A note is as wide as its own column.
    blocks += [(b, b['bbox'] if noted(b['bbox']) else None) for b in page.get('floats') or []]
    for block, column in blocks:
        if block['type'] == 'resource':
            box, body = block['bbox'], (block.get('resourceBlock') or {}).get('bodyRect')
            wrap = ((block.get('resourceBlock') or {}).get('resource') or {}).get('placement', {}).get('wrap')
            if body and wrap:
                # The text goes beside it, in the rest of the column.
                box = {'x': box['x'] + body['x'], 'y': box['y'], 'width': body['width'], 'height': box['height']}
            yield box, '', box['width']
        for line in block.get('lines') or []:
            if line.get('text', '').strip():
                box = line['bbox']
                end = max(column['x'] + column['width'], block['bbox']['x'] + block['bbox']['width']) if column else 1e9
                yield box, line['text'], max(min(box['width'], end - box['x']), 0)


def counts(tree):
    """Pairs of lines or objects that stand one over the other, those off the
    sheet, the titles alone at the foot of a column, the pages and the letters
    of the text. No place on a page holds a picture that is about as high as
    the page, so that one is not counted as off the sheet. The numbers of an
    index change with the pages, so digits are not letters."""
    overlaps = outside = letters = 0
    for page in tree['pages']:
        # The places of vertical text are on the axes of its lines.
        sheet = (page.get('flow') or {}).get('rotation') or page
        wide, high = sheet.get('width') or 1e9, sheet.get('height') or 1e9
        boxes = []
        for b, text, width in rows(page):
            letters += sum(map(str.isalpha, text))
            left, top, right, foot = b['x'], b['y'], b['x'] + b['width'], b['y'] + b['height']
            outside += (right > wide + 2 or foot > high + 2 or left < -2 or top < -2) and (bool(text) or b['height'] < high * .8)
            boxes.append((left, top, left + width, foot))
        for i, (left, top, right, foot) in enumerate(boxes):
            overlaps += sum(min(right, b[2]) - max(left, b[0]) > 3 and min(foot, b[3]) - max(top, b[1]) > 4 for b in boxes[i + 1:])
    return {'overlaps': overlaps, 'off the sheet': outside, 'titles alone': len(alone(tree)), 'pages': len(tree['pages']),
            'letters': letters}


def misprinted(tree):
    """A fault that the pages of a tree of 1.x show by themselves, or nothing:
    a figure for the whole page at the width of one column, or a figure in the
    text that is wider than its column."""
    for page in tree['pages']:
        columns = [column['bbox']['width'] for column in page['columns']]
        whole = page.get('contentArea', {}).get('width', 0)
        for block in page.get('floats') or []:
            placement = ((block.get('resourceBlock') or {}).get('resource') or {}).get('placement') or {}
            width = block['bbox']['width']
            if placement.get('span') == 'page' and width < whole - 1 and any(abs(width - own) < .5 for own in columns):
                return 'a figure across the page has the width of one column'
        for column in page['columns']:
            for block in column['blocks']:
                body = (block.get('resourceBlock') or {}).get('bodyRect') or {}
                if body.get('width', 0) > column['bbox']['width'] + 1:
                    return 'a figure in the text is wider than its column'
    return ''
