"""Damage the chapters that project-host.mjs read, for parse-host.mjs and parse_probe.

  python3 rust/migration/damaged-cases.py < "$out/reference" > "$out/damaged"

Every chapter is cut to a stretch of its lines and gets one to three faults: a
mark lost, doubled or put in, the end cut off, a line taken out, repeated or
moved in. The seed is fixed. Read the result with parse-diff.py.
"""
import json
import random
import re
import sys

MARKS = ["*", "**", "_", "`", "$", "$$", "[", "]", "{", "}", "(", ")", ":::", "```", "\\", "|", "^", "~~", "==", ":",
         "<", ">", "#", '"', "---", "[^", "[@", "\u200f", "\ufeff", "\r\n"]
SPOT = re.compile(r'[*_`$\[\]{}()|^~=:<>#"\\@-]')
random.seed(int(sys.argv[1]) if len(sys.argv) > 1 else 2443)


def fault(text):
    at = random.choice([m.start() for m in SPOT.finditer(text)] or [0])
    kind = random.randrange(7)
    if kind == 0:
        return text[:at] + text[at + 1:]
    if kind == 1:
        return text[:at] + text[at:at + 1] * 2 + text[at + 1:]
    if kind == 2:
        to = random.randrange(len(text) + 1)
        return text[:to] + random.choice(MARKS) + text[to:]
    if kind == 3:
        return text[:at]
    lines = text.split("\n")
    i = random.randrange(len(lines))
    if kind == 4:
        del lines[i]
    elif kind == 5:
        lines.insert(random.randrange(len(lines) + 1), lines[i])
    else:
        lines[i] = "    " + lines[i]
    return "\n".join(lines)


seen = set()
for line in sys.stdin:
    book = json.loads(line)
    for ch in book["chapters"]:
        if ch["markdown"] in seen:
            continue
        seen.add(ch["markdown"])
        lines = ch["markdown"].split("\n")
        # The front matter stays with some of them.
        start = 0 if random.random() < 0.3 else random.randrange(len(lines))
        text = "\n".join(lines[start:start + random.randint(5, 120)])
        for _ in range(random.randint(1, 3)):
            text = fault(text)
        print(json.dumps(dict(file=book["file"], request=book["request"], config=book["config"],
                              chapters=[dict(ch, markdown=text)]), ensure_ascii=False))
