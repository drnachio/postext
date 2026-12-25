"""Writes books.json: what 1.x reports about the pages of some small books.

`tests/books_of_findings.rs` composes the same books and compares the kinds
listed here. `python3 migration/findings/books.py` from `rust/`, with Bun in
the path or in BUN.
"""
import concurrent.futures, json, os, pathlib, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).parent
KINDS = """afterText floatShrunk unplaced openerFloat headingClaimsColumn cjkMarksExceedLeading
rubyExceedsLeading kuntenExceedsLeading cjkLooseLine overlayOutsideComposedPage overlayFrameUnknown
overlayRegionMissing overlayRegionOutOfBounds overlayRegionOverlap exerciseNoAnswer exerciseWordUnplaced""".split()
BOOKS = {}
mm = lambda n: {"value": n, "unit": "mm"}
pt = lambda n: {"value": n, "unit": "pt"}


def book(name, text, config, resources={}):
    files, listed = {"1.md": text}, []
    for id, (w, h, placement) in resources.items():
        files[f"{id}.svg"] = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}"/></svg>'
        listed.append({"id": id, "kind": "svg", "typeId": "figure", "file": f"{id}.svg", "width": w, "height": h, **({"placement": placement} if placement else {})})
    files["preset.json"] = json.dumps({"version": 2, "configVersion": 29, "id": name, "name": name, "locale": "en",
        "chapters": [{"title": "One", "file": "1.md"}], "config": {"locale": "en", **config}, "resources": listed}, ensure_ascii=False)
    BOOKS[name] = files


words="Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat."
def para(cite,n=12): return "\n\n".join((f"See :ref{{#f}} here. " if i==cite else "")+words for i in range(n))+"\n"
base={"page":{"sizePreset":"custom","width":mm(170),"height":mm(240),"dpi":96},"bodyText":{"fontSize":pt(10),"lineHeight":pt(14)},"layout":{"layoutType":"double"}}
def cfg(**k):
    c=json.loads(json.dumps(base)); c.update(k); return c
book("shrink",para(0),cfg(),{"f":(300,900,{"shrink":"page","span":"column"})})
book("over",para(0),cfg(),{"f":(300,1500,{"shrink":"page","span":"column","minScale":.9})})
side={"layoutType":"oneAndHalf","sideColumnPercent":30,"sideColumnRole":"floats"}
book("sideslot",para(1),cfg(layout=side),{"f":(600,3500,{"span":"side","shrink":"slot","minScale":.3})})
book("sidepage",para(1),cfg(layout=side),{"f":(600,6000,{"span":"side","shrink":"page","minScale":.3})})
book("sideover",para(1),cfg(layout=side),{"f":(600,6000,{"span":"side","shrink":"page"}),})
small={"page":{"sizePreset":"custom","width":mm(100),"height":mm(60),"dpi":150,"margins":{"top":mm(10),"bottom":mm(10.48),"left":mm(10),"right":mm(10)}},"layout":{"layoutType":"oneAndHalf","sideColumnPercent":20,"sideColumnRole":"floats","gutterWidth":mm(3)},"bodyText":{"fontSize":pt(10),"lineHeight":pt(14),"textAlign":"left","firstLineIndent":pt(0)},"paragraphStyles":[{"id":"v"}],"calloutStyles":[{"id":"n","backgroundEnabled":False,"padding":pt(0)}],"header":{"elements":[]},"footer":{"elements":[]}}
v=lambda t:f':::paragraphs{{style="v"}}\n{t}\n:::\n\n'
box=lambda c,n:':::callout{type="n" span="side"}\n'+"".join(v(f"{c}{i+1}") for i in range(n))+":::\n\n"
book("after","".join(v(f"Line {i} of the text.") for i in (1,2,3))+box("A",5)+box("B",5),small)
two={**small,"headings":{"levels":[{"level":2,"breakBefore":{"enabled":False}}]},"headingStyles":[{"id":"plain","layout":{"layoutType":"single"}}]}
book("unplaced",v("Line 1 of the text.")+'## Section {style="plain"}\n\n'+v("Line 1 of the text.")+box("A",6)+box("B",6),two)
book("afterfig",v("Line 1 of the text. See :ref{#f}, :ref{#g} and :ref{#h}."),small,{k:(300,900,{"span":"side"}) for k in "fgh"})

def tight(loc,size,lead,**k):
    b={"fontSize":pt(size),"lineHeight":pt(lead)}
    c={"locale":loc,"page":{"sizePreset":"custom","width":mm(100),"height":mm(150)},"layout":{"layoutType":"single"},"bodyText":b}
    for a,v in k.items(): c[a]=v
    return c
T={
"m1":("zh-Hans",10,14,":dots[不可]輕忽\n\n`x` *，*甲\n\n*不可*輕忽\n\n*abc*輕忽\n\nText[^1].\n\n[^1]: 注 :dots[不可]\n",{}),
"m2":("ja",20,31,':dots[甲]{position="over"}:dots[丙]\n\n:side[大切]な :book[牡丹亭] :name[李白]\n',{}),
"m3":("zh-Hans",10,12,"# 紅樓:dots[不可]夢\n\n甲乙\n\n## 二:dots[不可]\n\n甲 [x](https://a.b) :dots[乙]\n",{}),
"r1":("zh-Hans",10,14,"{紅樓|hóng|lóu}夢\n\n甲乙{紅樓|hóng|lóu}夢"+"甲乙丙丁戊己庚辛壬癸"*12+"{紅樓|hóng|lóu}\n",{}),
"r2":("ja",20,24,"1. {漢字|かん|じ}\n2. {漢字|かんじ}\n",{}),
"r3":("ja",10,12,"春[^1]。\n\n[^1]: 注。\n",{"footnotes":{"markerPosition":"side"}}),
"r4":("zh-Hant-TW",20,24,"{紅|ㄏㄨㄥˊ}{樓|ㄌㄡˊ}\n\n{紅|ㄏㄨㄥ}\n",{"ruby":{"position":"over"}}),
"r5":("zh-Hant-TW",20,24,"{紅|ㄏㄨㄥˊ}{樓|ㄌㄡˊ}\n",{}),
"r6":("zh-Hant-TW",20,32,'讀:book[牡丹亭]，:dots[不可]{style="sesame"}輕忽。\n\n作者{都云|dōu|yún}痴，{誰解|shuí|jiě}\n',{}),
"k1":("ja",10,13,':kunten[學]{okuri="ビ"}而時\n\n:kunten[不]{kaeri="二"}亦説乎\n',{}),
"k2":("ja",20,36,':kunten[不]{kaeri="二"}二三四五六七八九十甲乙丙丁戊己庚辛壬癸:kunten[説]{okuri="ニ"}乎\n',{"cjk":{"kunten":{"placement":"interlinear"}}}),
"v1":("ja",20,28,":dots[不可]輕忽\n\n{漢字|かんじ}甲:side[大切]な\n",{"layout":{"layoutType":"single","writingMode":"vertical-rl"}}),
"t1":("ja",20,24,"甲\n\n| a :dots[大切] | b |\n|---|---|\n| {漢字|かんじ} | :dots[乙] |\n\n甲\n",{}),
}
for n,(loc,s,l,t,k) in T.items(): book(n,t,tight(loc,s,l,**k))

def claim(y,span="column",lt="double",lead="{titleText}",**k):
    lev={"level":1,"span":span,"breakBefore":{"enabled":False},"advancedDesign":{"enabled":True,**k,"slot":{"elements":[{"kind":"text","id":"lead","content":lead,"fontSize":pt(20),"overflow":"wrap","placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(0),"y":pt(y)}}}]}}}
    return {"page":{"sizePreset":"custom","width":pt(400),"height":pt(400),"dpi":72,"margins":{"top":pt(20),"bottom":pt(20),"left":pt(20),"right":pt(20)}},"layout":{"layoutType":lt},"bodyText":{"fontSize":pt(10),"lineHeight":pt(14)},"header":{"elements":[]},"footer":{"elements":[]},"headings":{"levels":[lev]}}
t="# Letter\n\nText.\n"
P=("Words of the text that fill a line or two of the column. "*6).strip()+"\n\n"
book("c1",t,claim(360)); book("c2",t,claim(300)); book("c3",t,claim(360,lt="single"))
book("c4","# Letter\n\n:::columnbreak\n\nText.\n\n# Next\n\n::pagebreak\n\nMore.\n",claim(360))
book("c5",t,claim(10,minHeight=pt(350)))
book("c6",P+"# Letter\n\nText.\n\n"+P*3+"# B\n\n"+P,claim(330))
book("c7",P*6+"# Letter\n\nText.\n\n## C\n\nT\n",claim(200))
book("c8","# Letter\n",claim(360))
o={"layout":{"openerFloats":"warn"}}
fig={"pic":(300,150,None)}
book("o1",'# Title\n\n:::callout{placement="top"}\nBoxed.\n:::\n\nWords.\n',o)
book("o2","# Title\n\nSee :ref{#pic} here.\n\nMore words.\n",o,fig)
b=':::callout{placement="top"}\nBoxed.\n:::\n\n'
book("o3","# Title\n\n"+b+b+"Words.\n\n# Next\n\n"+b+"Words.\n",o)
book("o4","Words.\n\nSee :ref{#pic} here.\n\n"+P*20+"## Sub\n\nSee :ref{#two}.\n\n:::part{title=\"P\"}\n:::\n\nMore :ref{#three}\n",o,{**fig,"two":(300,150,None),"three":(300,150,None)})
book("o5","# Title\n\n:::callout{span=side}\nBoxed.\n:::\n\nSee :ref{#pic} here.\n",{"layout":{"openerFloats":"warn","layoutType":"oneAndHalf","sideColumnRole":"floats"}},{"pic":(300,150,{"span":"side"})})


# Exercises laid over a composed page.
def frame(name, x, y, w, h, **more):
    return {"name": name, "placement": {"anchor": {"to": "page", "edge": "top-left"}, "offset": {"x": mm(x), "y": mm(y)}}, "width": mm(w), "height": mm(h), "optional": True, **more}


def sheet(frames, **more):
    return {"page": {"sizePreset": "custom", "width": mm(148), "height": mm(210)}, "layout": {"layoutType": "single"}, "pageTemplates": [{"id": "t", "area": "trim", "frames": frames}], **more}


FRAMES = [frame("main", 15, 15, 118, 50, flow=True), frame("blank", 20, 80, 40, 10), frame("turned", 70, 80, 40, 10, rotate=30), frame("lines", 20, 110, 100, 30)]
page = lambda *exercises: '::::page{template="t"}\nWords.\n\n' + "\n\n".join(exercises) + "\n::::\n"
exercise = lambda attrs, *items: ":::exercise{overlay " + attrs + "}\n" + "\n".join(items) + "\n:::"
book("overlay-gaps", exercise('type="gaps" #lost', '- {a}{rect="0 0 10mm 5mm"}') + "\n\n" + page(exercise('type="gaps" #ex bar="#nobar"',
    '- one {at="#nowhere"}', '- two {rect="1 2 3"}', '- three {rect="10mm 10mm 20mm 10mm"}', '- four {rect="15mm 12mm 20mm 10mm"}', '- five {rect="-5mm 40mm 20mm 10mm"}')), sheet(FRAMES))
book("overlay-marks", page(exercise('type="gaps"', '- name: [[a | b]] {at="#blank"}', '- [[c]]{key="k" at="#blank" rect="50% 0 60% 1cm"} and [[d]]', '- [[e]] {at="#turned"}', "- last"),
    exercise('type="mark"', '- [x] yes {at="blank"}', '- no {rect="1in 7em 72pt 40"}', "- [[none]]")), sheet(FRAMES))
book("overlay-choice", page(exercise('type="choice"', '- [ ] A {rect="20mm 96mm 8mm 8mm"}', '- [x] B {rect="22mm 98mm 8mm 8mm"}', "- [ ] C"),
    exercise('type="truefalse"', '- [x] a {trueAt="#blank" falseAt="#lines"}', '- [ ] b {trueAt="#blank"}', '- [ ] c {at="#blank" falseAt="#zzz"}', '- [ ] d {at="#lines" rect="0 0 200mm 5mm"}')), sheet(FRAMES))
book("overlay-open", page(exercise('type="open" at="#none" bar="10mm 200mm"', "Write.", ":::solution", "Answer.", ":::"), exercise('type="open"', '- t1 {at="#lines" lines="3"}', "- t2"),
    exercise('type="order"', '- first {at="#lines"}', "- second"), exercise('type="choice"', "Pick [[(a) | b]] now.")), sheet(FRAMES))
book("overlay-mirror", page(exercise('type="gaps"', '- [[a]] {rect="140mm 10mm 20mm 8mm"}', '- [[b]] {at="#blank"}', '- [[c]] {rect="20mm 80mm 10mm 5mm"}')), sheet(FRAMES, locale="ar"))
book("overlay-grid", page(exercise('type="crossword"', '- ab {at="#blank"}', '- cd {at="#lines"}')), sheet(FRAMES))
book("overlay-off", page(exercise('overlay="false" type="gaps"', '- [[a]] {rect="1 2"}')) + "\n" + page().replace('"t"', '"unknown"').replace("Words.", exercise('type="gaps"', "- [[a]]")), sheet(FRAMES))


def read(name):
    with tempfile.TemporaryDirectory() as folder:
        for path, text in BOOKS[name].items():
            pathlib.Path(folder, path).write_text(text)
        cli = HERE / "../../../packages/postext-cli/src/main.ts"
        bun = os.environ.get("BUN", "bun")
        run = subprocess.run([bun, cli, "check", folder, "--report-format", "json", "-q"], capture_output=True, text=True)
    found = json.loads(run.stdout)["warnings"]
    return {"name": name, "files": BOOKS[name], "findings": [f for f in found if f["kind"] in KINDS]}


if __name__ == "__main__":
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(read, BOOKS))
    (HERE / "books.json").write_text(json.dumps({"kinds": KINDS, "books": rows}, ensure_ascii=False, indent=1) + "\n")
    print(len(rows), "books,", sum(len(r["findings"]) for r in rows), "findings")
