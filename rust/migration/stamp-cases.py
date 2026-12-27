"""Write small projects with older rule stamps, for project-host.mjs and project_probe.

  python3 rust/migration/stamp-cases.py "$out/stamps" > "$out/cases"

Each public chapter opens with the settings of its book under four stamps, which
go through every rule version. Then come generated texts whose lines sit at the
edge of what the content tests of 1.x accept. Compare with project-diff.py.
"""
import json
import random
import subprocess
import sys
import zipfile
from pathlib import Path

out = Path(sys.argv[1])
STAMPS = [None, *range(30)]
total = 0


def case(stamp, config, layer, locale, text):
    global total
    d = out / f"{total // 1000:03}" / f"{total:06}"
    d.mkdir(parents=True)
    m = dict(version=2, id="stamp", name="Stamp", locale=locale, config=config,
             chapters={locale: [dict(title="One", file="one.md")]}, localized={locale: dict(config=layer)})
    if stamp is not None:
        m["configVersion"] = stamp
    (d / "preset.json").write_text(json.dumps(m, ensure_ascii=False), encoding="utf-8")
    (d / "one.md").write_bytes(text)
    print(json.dumps(dict(file=str(d / "preset.json"), request=None)))
    total += 1


paths = subprocess.check_output(["git", "ls-files", "-z", "*.postext",
    "apps/web/public/presets/**/preset.json"]).decode().rstrip("\0").split("\0")
seen = set()
for name in paths:
    if name.endswith(".postext"):
        f = zipfile.ZipFile(name)
        entry = next(s for s in f.namelist() if s.split("/")[-1] == "preset.json")
        root = entry[: -len("preset.json")]
        read = lambda s: f.read(root + s)
    else:
        read = lambda s, base=Path(name).parent: (base / s).read_bytes()
    m = json.loads(read("preset.json").decode("utf-8-sig"))
    chapters = m.get("chapters") or {}
    if isinstance(chapters, list):
        chapters = {m.get("locale", "en"): chapters}
    for locale, list_ in chapters.items():
        layer = (m.get("localized", {}).get(locale) or {}).get("config") or {}
        for ch in list_:
            if not ch.get("file"):
                continue
            text = read(ch["file"])
            if text in seen:
                continue
            seen.add(text)
            for k in range(4):
                case(STAMPS[(len(seen) * 7 + k * 8) % 31], m.get("config") or {}, layer, locale, text)

LINES = r'''
|text|  text|text  |  |	|*a*—b|"no"—and|said "—Hola|«non »—et|a – b|12–13|a—"b|«—b|`x`—y|a—\
well-known|1-2|a-1|é-ñ|क्-ष|ⅷ-b|Look:|**Look:**|Look: *|Look:_|- item|1. item|1) item|-item|* item|1.item|١. item|-  |- |+ a
# Title|## *Title* {a=b}|## Title {a=*b*}|####### no|#no|  # Title|## Title {a} b|## a [b](c)|## {x}{y_z}|# |## a {b {c}
:::callout|::: callout {x="}"}|:::callout{type=note}|:::callouts|:::callout x|:::|  :::  |:::columns{n=2}|::: paragraphs{style=a} |:::index
:::verse|:::verse{layout=lines}|:::verse{layout="auto"}|:::verse{layout = bayt}|:::verse{xlayout=lines}|a || b|a \\ b|\\|:::verses
::resource{id="a"}|::resource {id="a"} |::resource{id="a" x}|::resource{id=""}|text ::resource{id="a"}|::resourceful
a\|a \\ b|a\\b|a\\ |`a \\ b`|$a \\ b$|$$|$$a \\ b$$|*a*\|> a\|> b|>a \\ b|- a\|``x \\ y``|$$ a
:ref{id=a}|:ref {id=a}|:ref[a]|@fig|a@b|(@b)|@_a|[@a]|\ref{a}|placement = x|:warichu[a]|:book[a]|《a》|①|❶|Ⓐ|➀
```|~~~|```js `x`|``|    ```|```abc|~~~ Mermaid {x}|```mermaids|``` dot-x|````D2|  ```musicxml|```  plantuml
[ ] a|- [ ] a|- [x] a|> - [X] a|- [ ]a|1. [ ] a|-[ ] a|> > * [x]  b
:::page|:::strip{a}|::: page|:::pages|  :::page|---|***|- - -|--|-*-|_ _ _ _|    ---|===|+++
|a|b|\n||---|---|\n|---|:-:\n| - \n|:--:|\n| \| |\n|---|x|\n---||---
![a](b)|[![a](b)](c)|[a]: b|[a]: <b c> "t"|[^a]: b|[@a]: b|[a]: b c|[a]:|[a\]]: b|[ ]: b|[a]: b 'c' d|[a]: b (c)|text [a]: b
<https://a.b>|<a@b.c>|<a:b>|<ab:>|<b>|<mailto:a b>|<a@b c>|<math>|<m:math >|<math|math>|<mathx>|< math>|</math>
fpage: 3|  fpage : 3|xfpage: 3|fpage 3|a  |a   |   |b 	  |:mark[a]|漢字|かな|한글|（|㎡|㌔|ᄀ|𠮷
'''
marks = []
for row in LINES.strip("\n").split("\n"):
    # A row of tables writes its pipes with its own break.
    marks += row.split("\\n") if "\\n" in row else row.split("|")
random.seed(2443)
for i in range(4000):
    text = [random.choice(marks) for _ in range(random.randint(1, 7))]
    if i % 9 == 0:
        text = ["---", *text, random.choice(["---", "...", "--- ", "----"]), random.choice(marks)]
    end = random.choice(["\n", "\n", "\n", "\r\n"])
    body = end.join(text) + random.choice(["", end])
    stamp = random.choice([None, 0, 3, 5, 8, 9, 10, 11, 12, 17, 22, 25, 26, 28])
    config = random.choice([{}, {}, {"bodyText": {"verse": {"layout": "bayt"}}}, {"cjk": {"x": "字"}},
        {"citations": {"notes": "warichu"}}, {"headings": {"levels": [{"level": 1, "span": "page"}]}}])
    case(stamp, config, {}, random.choice(["en", "ja"]), body.encode())
print(total, "cases", file=sys.stderr)
