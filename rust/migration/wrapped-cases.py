"""Wrap the paragraphs of the chapters that project-host.mjs read at about 60 letters.

  python3 rust/migration/wrapped-cases.py < "$out/reference" > "$out/wrapped"

The public books keep each paragraph on one line. Many authors wrap theirs, and
then a mark may open on one line and close on the next. The attributes of a mark
stay whole: 1.x prints an index mark that is cut there. Read the result with
parse-host.mjs and parse_probe, and compare with parse-diff.py.
"""
import json
import re
import sys

# Lines that a block parser reads whole: headings, items, tables, fences, directives.
WHOLE = re.compile(r"\s*(#{1,6}\s|[-*+]\s|\d+[.)]\s|[٠-٩]+[.)]\s|:::|::[a-z]|\||\[\^?[^\]]*\]:|\$\$|<)|\s{4}|\t")


WIDE = re.compile("[\u3041-\u30ff\u3400-\u9fff“”‘’]")


def even(text):
    """Whether no attribute, code, link, formula or directive name is open at the end."""
    return (text.count("{") == text.count("}") and text.count("[") == text.count("]")
            and text.count("(") == text.count(")") and text.count("`") % 2 == 0 and text.count("$") % 2 == 0
            and text[-1] not in "]\\^~*_")


def wrap(line):
    quote = "> " if line.startswith("> ") else ""
    out = [[]]
    if len(WIDE.findall(line)) > len(line) // 3:
        # Chinese and Japanese are cut between two characters.
        parts = [line]
        while len(parts[-1]) > 60:
            cut = next((i for i in range(30, len(parts[-1])) if WIDE.match(parts[-1][i]) and even(parts[-1][:i])), None)
            if not cut:
                break
            parts[-1:] = [parts[-1][:cut], parts[-1][cut:]]
        return "\n".join(quote + p.removeprefix(quote) for p in parts)
    size = 0
    for word in re.findall(r"(?:\{[^{}]*\}|[^ {]|\{)*(?: |$)", line[len(quote):])[:-1]:
        word = word.removesuffix(" ")
        # A line may not open with the mark of another block.
        if size > 60 and word and (word[0].isalpha() or word[0] in "*_[:$`~(“«¿¡") and not WHOLE.match(word + " "):
            out.append([])
            size = 0
        out[-1].append(word)
        size += len(word) + 1
    return "\n".join(quote + " ".join(words) for words in out)


seen = set()
for row in sys.stdin:
    book = json.loads(row)
    for ch in book["chapters"]:
        text = ch["markdown"]
        if text in seen:
            continue
        seen.add(text)
        lines = text.split("\n")
        out = []
        front = lines[0].strip() == "---"
        fence = None
        # The lines of a poem, a comic or a data block are not a paragraph.
        kept = False
        for i, line in enumerate(lines):
            mark = re.match(r"\s*(`{3,}|~{3,})", line)
            if front:
                front = i == 0 or line.strip() != "---"
            elif fence:
                fence = None if mark and mark[1].startswith(fence) else fence
            elif mark:
                fence = mark[1]
            elif re.match(r":::\s*(verse|page|strip|terms|references|table|authors|composed)|::::", line):
                kept = True
            elif kept:
                kept = not re.match(r":::+\s*$", line)
            elif len(line) > 70 and not WHOLE.match(line):
                line = wrap(line)
            out.append(line)
        wrapped = "\n".join(out)
        if wrapped != text:
            print(json.dumps(dict(file=book["file"], request=book["request"], config=book["config"],
                                  chapters=[dict(ch, markdown=wrapped)]), ensure_ascii=False))
