#!/usr/bin/env python3
"""Requests for reflow-styles: settings of boxes, also in vertical and right-to-left books."""
import json
pt=lambda v:{"value":v,"unit":"pt"};em=lambda v:{"value":v,"unit":"em"};hx=lambda h:{"hex":h,"model":"hex"}
SVG='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="11"/></svg>'
RES=[{"id":"ring","typeId":"figure","kind":"svg","createdAt":1,"svg":{"fileId":"ring.svg","width":24,"height":24}}]
out=[]
MD='# Bees\n\nSome text.\n\n:::callout{type="x"%s}\nBees **fly** over the *garden*.\n\nA second paragraph.\n\n- One\n- Two\n:::\n\nMore.\n'
def add(k,style,attrs='',cfg={},md=None,locale='en'):
    c={"calloutStyles":[{"id":"x",**style}]};c.update(cfg)
    out.append(dict(key=k,markdown=md or MD%(' '+attrs if attrs else ''),config=c,resources=RES,files={"ring.svg":SVG},locale=locale))
T='title="Honey"';L='label="Honey"'
S={
 'plain':{}, 'none':{"backgroundEnabled":False}, 'pad':{"padding":{"top":pt(3),"right":pt(6),"bottom":pt(9),"left":pt(12)}},
 'flush':{"padding":{"bottom":pt(0)}}, 'margins':{"marginTop":pt(20),"marginBottom":pt(5)},
 'border':{"border":{"enabled":True,"color":hx("#aa0000"),"width":pt(1.5)}},
 'sides':{"border":{"enabled":False,"color":hx("#aa0000"),"width":pt(1.5),"sides":{"top":{"enabled":True},"left":{"enabled":True,"width":pt(3)}}}},
 'offside':{"border":{"enabled":True,"color":hx("#aa0000"),"width":pt(1.5),"sides":{"right":{"enabled":False}}}},
 'round':{"borderRadius":pt(6)}, 'corners':{"borderRadius":{"topLeft":pt(6),"bottomRight":pt(3)}},
 'gradient':{"background":{"kind":"linear","angle":30,"stops":[{"offset":0,"color":hx("#ffeecc")},{"offset":1,"color":hx("#ccddff")}]}},
 'points':{"background":{"kind":"linear","from":[0,0],"to":[1,1],"stops":[{"offset":0,"color":hx("#ffeecc")},{"offset":0.4,"color":hx("#ffffff")},{"offset":1,"color":hx("#ccddff")}]}},
 'radial':{"background":{"kind":"radial","center":[0.3,0.2],"stops":[{"offset":0,"color":hx("#ffeecc")},{"offset":1,"color":hx("#ccddff")}]}},
 'body':{"body":{"fontFamily":"Open Sans","fontSize":pt(9),"lineHeight":pt(12),"color":hx("#223344"),"textAlign":"left","fontWeight":700,"letterSpacing":em(0.05),"wordSpacing":em(0.1)}},
 'slant':{"body":{"italic":True,"smallCaps":True,"textAlign":"center"}},
 'ink':{"background":hx("#1f2124"),"body":{"color":hx("#ffffff"),"boldColor":hx("#ffffff"),"italicColor":hx("#ffe066"),"boldFontWeight":400}},
 'inkbold':{"body":{"color":hx("#334455")}},
 'space':{"body":{"paragraphSpacing":True}}, 'spacelen':{"body":{"paragraphSpacing":pt(4),"firstLineIndent":pt(0)}},
 'hang':{"body":{"hangingIndent":True,"firstLineIndent":pt(12)}}, 'hanglen':{"body":{"hangingIndent":pt(14)}}, 'hangown':{"body":{"hangingIndent":pt(14),"firstLineIndent":pt(5)}},
 'lists':{"lists":{"color":hx("#aa3300")}},
}
for side in('left','right','top','start','end'): S['stripe-'+side]={"stripe":{"enabled":True,"side":side,"width":pt(4),"color":hx("#336699")},"borderRadius":pt(3)}
S['stripe-border']={"stripe":{"enabled":True,"side":"left","width":pt(4)},"border":{"enabled":True,"color":hx("#aa0000"),"width":pt(1)}}
for k,s in S.items(): add(k,s,T)
TS={"fontFamily":"Open Sans","fontSize":pt(14),"fontWeight":400,"italic":True,"color":hx("#118833"),"textTransform":"uppercase","gap":pt(7),"letterSpacing":em(0.1),"indent":pt(10),"lineHeight":pt(17)}
add('title',{"titleStyle":TS},T); add('title-body',{"titleStyle":TS,"body":{"fontSize":pt(9)}},T)
add('heading-dark',{"background":hx("#101820")},T,{"headings":{"color":hx("#ffffff")},},'# Bees\n\n:::callout{type="x"}\n## Hive\n\nText.\n:::\n')
I={'glyph':{"kind":"glyph","glyph":"!","color":hx("#cc2200")},'dot':{"kind":"shape","shape":"dot","color":hx("#cc2200")},'ringed':{"kind":"shape","color":hx("#cc2200"),"strokeWidth":pt(2)},
 'pic':{"kind":"resource","resourceId":"ring"},'tint':{"kind":"resource","resourceId":"ring","tint":hx("#118833")},'wide':{"kind":"resource","resourceId":"ring","size":pt(12),"width":pt(30)}}
for k,i in I.items():
    add('icon-'+k,{"icon":i},T); add('stripe-icon-'+k,{"icon":i,"stripe":{"enabled":True,"side":"left","width":pt(20)}},T)
    for c in('left','right'): add(f'corner-{c}-{k}',{"icon":{**i,"position":"corner","cornerSide":c},"border":{"enabled":True,"color":hx("#aa0000"),"width":pt(1)}},T)
add('end-icon',{"icon":I['glyph'],"stripe":{"enabled":True,"side":"right","width":pt(20)}},T)
add('corner-stripe',{"icon":{**I['dot'],"position":"corner"},"stripe":{"enabled":True,"side":"right","width":pt(6)}},T)
add('corner-top',{"icon":{**I['dot'],"position":"corner"},"stripe":{"enabled":True,"side":"top","width":pt(6)}},T)
LB={"position":"top-left","background":hx("#2f4f7a"),"color":hx("#ffffff"),"fontWeight":700,"paddingX":pt(6)}
add('label',{"label":LB},L); add('label-type',{"label":{**LB,"fontFamily":"Open Sans","fontSize":pt(8),"borderRadius":pt(3)}},L)
add('label-joined',{"label":{**LB,"joined":True,"color":hx("#112233")}},L); add('label-own',{"label":{**LB,"joined":True,"ownBackground":True}},L)
add('label-nopad',{"label":{**LB,"paddingX":pt(0)}},L); add('label-both',{"label":LB},T+' label="Tab"'); add('label-default',{"label":{}},L)
def text(k,cfg,md):
    out.append(dict(key='text-'+k,markdown=md,config=cfg,resources=RES,files={"ring.svg":SVG},locale='en'))
TEXT='# Bees\n\nThey **fly** over the *garden* and ***hum***. See [the hive](#hive).\n\nA second paragraph.\n\n> A quote with *stress* and **force**.\n\n## Hive {#hive}\n\nFirst.\n\nThen.\n'
LIST='Before.\n\n- One\n  - Inner\n    - Deep\n- Two\n\n1. First\n2. Second\n   1. Below\n\nAfter.\n'
def body(**v): return {"bodyText":v}
for k,v in {
 'plain':{}, 'face':dict(fontFamily="Open Sans",fontSize=pt(10),lineHeight=pt(15),color=hx("#223344"),fontWeight=700,wordSpacing=em(0.1)),
 'left':dict(textAlign="left"), 'ragged':dict(textAlign="left",hyphenation={"ragged":True}), 'nohyphen':dict(hyphenation={"enabled":False}),
 'space':dict(paragraphSpacing=True), 'spacelen':dict(paragraphSpacing=pt(4),firstLineIndent=pt(0)), 'hang':dict(hangingIndent=True),
 'after':dict(indentAfterHeading=False), 'orphans':dict(avoidOrphans=False,widowMinLines=4), 'emph-bold':dict(emphasis="bold"),
 'emph-color':dict(emphasis="color"), 'emph-over':dict(emphasis="overline"), 'light':dict(color=hx("#ffffff"),boldColor=hx("#ffff00")),
 'weights':dict(boldFontWeight=400,boldColor=hx("#000000"),italicColor=hx("#aa0000")),
 'ref':dict(referenceColor=hx("#aa0000"),referenceBold=False,referenceItalic=True),
 'quote':dict(blockquote={"color":hx("#118833"),"italic":False,"indent":pt(12),"firstLineIndent":pt(5)})}.items(): text(k,body(**v),TEXT)
U=dict(marginTop=pt(4),marginBottom=pt(6),itemSpacing=pt(2),color=hx("#aa3300"),fontWeight=400)
text('lists',{},LIST); text('lists-ul',{"unorderedLists":U},LIST); text('lists-ol',{"orderedLists":{**U,"fontFamily":"Open Sans"}},LIST)
text('lists-both',{"unorderedLists":U,"orderedLists":U},LIST); text('lists-size',{"orderedLists":{"numberFontSize":em(0.8)}},LIST)
text('lists-levels',{"unorderedLists":{"levels":[{"level":2,"color":hx("#00aa00"),"bulletChar":"–"}]}},LIST)
P={'plain':{}, 'type':dict(fontFamily="Open Sans",fontSize=pt(10),lineHeight=pt(12),color=hx("#334455"),fontWeight=700,italic=True,textAlign="center"),
 'gaps':dict(marginTop=pt(10),marginBottom=pt(6),spaceBetween=pt(2)), 'inset':dict(indent=pt(12),endIndent=pt(6),firstLineIndent=pt(8)),
 'hang':dict(hangingIndent=pt(14)), 'hangown':dict(hangingIndent=pt(14),firstLineIndent=pt(4)), 'caps':dict(smallCaps=True,letterSpacing=em(0.05)),
 'upper':dict(textTransform="uppercase",wordSpacing=em(0.1)), 'emph':dict(boldColor=hx("#aa0000"),italicColor=hx("#00aa00"),boldFontWeight=400),
 'nohyphen':dict(hyphenation=False), 'keep':dict(wordBreak="keep-all")}
PAR=':::paragraphs{style=x}\nOne **bold** and *slant*.\n\nTwo.\n\nThree.\n:::\n'
for k,v in P.items():
    s={"paragraphStyles":[{"id":"x",**v}]}
    text('style-'+k,s,'Before.\n\n'+PAR+'\nAfter.\n')
    text('boxed-'+k,{**s,"calloutStyles":[{"id":"x","body":{"fontSize":pt(9),"color":hx("#112233")}}]},':::callout{type="x"}\nBefore.\n\n'+PAR+":::\n")
X={"paragraphStyles":[{"id":"x",**P['type']},{"id":"y",**P['gaps']}]}
for k,m in {'align':':::paragraphs{align=end}\nOne.\n\nTwo.\n:::','indent':':::paragraphs{style=x indent=12pt endIndent=6pt}\nOne.\n\nTwo.\n:::',
 'nest':':::paragraphs{style=x}\nOne.\n\n:::paragraphs{style=y}\nTwo.\n\nThree.\n:::\n\n:::paragraphs{align=center}\nFour.\n:::\n\nFive.\n:::',
 'unknown':':::paragraphs{style=z}\nOne.\n:::','twice':':::paragraphs{style=y}\nOne.\n:::\n\n:::paragraphs{style=y}\nTwo.\n:::'}.items(): text('fence-'+k,X,'Before.\n\n'+m+'\n\nAfter.\n')
def cell(t,**v): return {"content":t,**v}
ROWS=[[cell("Season",isHeader=True,rowSpan=2),cell("Yield",isHeader=True,colSpan=2),{"content":"","hiddenBy":[0,1]}],
      [{"content":"","hiddenBy":[0,0]},cell("Wax",isHeader=True),cell("Honey",isHeader=True)],
      [cell("Spring"),cell("**1**",align="right"),cell("2",verticalAlign="middle")],
      [cell("Summer"),cell("3",align="center",backgroundColor=hx("#ffee99")),cell("*4*")],[cell("Autumn"),cell("5"),cell("6")]]
def table(k,style={},caption={},kind=None,named=None,cfg={}):
    c={"tableStyle":style,"captionStyle":caption,**cfg}
    if kind is not None: c["resourceTypes"]=[{"id":"table","name":"Table","captionPrefix":"Table","numberingTemplate":"{n}","captionStyle":kind}]
    t={"model":{"rows":ROWS,"columnWidths":[1,1,1],"headerRowCount":2}}
    if named is not None: c["tableStyles"]=[{"id":"n",**named}]; t["styleId"]="n"
    r={"id":"t","typeId":"table","kind":"table","createdAt":1,"caption":"Yield of the **hive**","note":"Own *data*.","table":t}
    out.append(dict(key='table-'+k,markdown='See :ref{id="t"}.\n\nMore.\n',config=c,resources=[r],files={},locale='en'))
TB=dict(bodyFontFamily="Open Sans",bodyFontSize=pt(7),bodyColor=hx("#223344"),headerFontSize=pt(9),headerColor=hx("#ffffff"),headerBackground=hx("#336699"),
 headerItalic=True,headerTextTransform="uppercase",headerLetterSpacing=pt(0.5),cellPadding=pt(3),bodyAlternateBackgroundEnabled=True,hyphenation=True)
CP=dict(fontFamily="Open Sans",fontSize=pt(7),color=hx("#445566"),labelColor=hx("#aa0000"),align="center",gap=pt(5),position="above",descriptionItalic=True,
 backgroundEnabled=True,background=hx("#eeeeee"),note=dict(fontSize=pt(6),color=hx("#118833"),align="right",italic=True))
table('plain'); table('type',TB); table('caption',{},CP); table('named',{},{},None,TB); table('named-over',TB,{},None,{}); table('kind',{},{},CP); table('kind-over',{},CP,{"labelBold":False})
table('own-line',{},dict(labelLine="own",labelAlign="center"))
for r in('none','outer','horizontal','booktabs'): table('rules-'+r,dict(rules=r,borderWidth=pt(1),borderColor=hx("#aa0000")))
table('no-borders',dict(borders=False)); table('spans-full',dict(rules='booktabs',spanRules='full')); table('no-head-fill',dict(headerBackgroundEnabled=False,headerBold=False))
table('light',dict(headerBackgroundEnabled=False,headerColor=hx("#ffffff")))
CODE='Before.\n\n```js {title="Hive" highlight="2" lineNumbers}\nlet a = 1; // <1>\nreturn "x";\n```\n\nAfter.\n'
K=dict(fontFamily="Open Sans",fontSize=pt(7),lineHeight=pt(9),color=hx("#223344"),background=hx("#eef2f6"),border=dict(enabled=True,width=pt(1),color=hx("#aa0000")),borderRadius=pt(4),
 padding=dict(top=pt(2),right=pt(4),bottom=pt(6),left=pt(8)),marginTop=pt(9),marginBottom=pt(3),lineNumberColor=hx("#00aa00"),highlightBackground=hx("#ddffdd"),tabSize=2)
for k,v in {'plain':{},'set':K,'title':{**K,"titleStyle":dict(fontSize=pt(9),color=hx("#aa00aa"),fontWeight=400)},'label':{**K,"label":dict(background=hx("#223344"),color=hx("#ffffff"))}}.items():
    text('code-'+k,{"codeStyle":v},CODE)
TERMS=':::terms\npdfua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\n  description: The *ISO* standard.\nkerning:\n  term: kerning\n  description: The space **between** letters.\n:::\n\n'
def app(k,m,c={},l='en'): out.append(dict(key='app-'+k,markdown=m,config=c,resources=[],files={},locale=l))
NOTES='Bees[^a] and wax[^b].\n\nMore.\n\n[^a]: First *note*.\n\n[^b]: Second **note**.\n'
app('notes',NOTES); app('notes-set',NOTES,{"footnotes":dict(fontSize=pt(7),lineHeight=pt(9),color=hx("#445566"),textAlign="left",spaceBetween=pt(3))})
TOC='Before.\n\n:::toc\n\n:::part{title="First"}\n\n# One\n\nText.\n\n# Three {subtitle="By me"}\n'
app('toc',TOC); G=TERMS+'We tag for :gls{pdfua} and :gls{kerning}, then :gls{pdfua}.\n\n:::glossary\n'
app('gloss',G); app('gloss-style',G,{"glossary":{"paragraphStyle":"x"},"paragraphStyles":[{"id":"x",**P['type'],"hangingIndent":pt(9),"spaceBetween":pt(2)}]})
IX='A :index{term="Bee"} b :index{term="Bee" sub="queen"} c :index{term="Wax"}.\n\n:::index\n'
app('index',IX); app('index-set',IX,{"index":dict(fontFamily="Open Sans",fontSize=pt(8),lineHeight=pt(10),color=hx("#223344"),entrySpacing=pt(1),turnoverIndent=pt(12),indent=pt(6),groups=dict(fontSize=pt(9),color=hx("#aa0000"),fontWeight=600,italic=True,marginTop=pt(5)))})
MK='A :mark[bright *word*]{style="m"} and :mark[plain]{style="n"}.'
app('marks',MK,{"markStyles":[{"id":"m","background":hx("#336699"),"opacity":60,"color":hx("#ffffff"),"paddingX":pt(2),"paddingY":pt(1),"borderRadius":pt(2),"decorationBreak":"clone"},
 {"id":"n","backgroundEnabled":False,"line":{"position":"through","style":"wavy","color":hx("#aa0000"),"thickness":pt(1)}}]})
app('chars','A :span[styled *word*]{style="c"} :smallcaps[Small].',{"characterStyles":[{"id":"c","fontFamily":"Open Sans","fontSize":pt(8),"fontWeight":600,"italic":True,"color":hx("#aa0000"),"letterSpacing":em(0.1),"wordSpacing":em(0.2),"smallCaps":True}]})
CJ=':dots[重点]と:dots[白]{style=circle fill=open pos=under}と:sideline[傍線]{style=wavy pos=over}と:sideline[二線]:name[人]:name[山]:book[書名]。'
KU='本文:warichu[割注の文]続き:kunten[敬]{tate kaeri="二"}:kunten[:ruby[未]{rt="いま"}]{kaeri="レ" okuri="ダ"}嘗:ruby[中]{rt="ㄓㄨㄥ" pos=right}と:ruby[下]{rt="した" pos=under}。'
CK={"cjk":{"annotationColor":hx("#aa0000"),"bookTitleMark":"wavy","ruby":{"fontFamily":"Open Sans","fontSize":em(0.4),"color":hx("#00aa00")},"warichu":{"fontSize":em(0.55)},"kunten":{"fontSize":em(0.45),"color":hx("#0000aa")}}}
app('cjk',CJ,{},'ja'); app('cjk-set',CJ,CK,'ja'); app('kanbun',KU,{},'ja'); app('kanbun-set',KU,CK,'ja')
app('tcy','平成:tcy[29]年12月:upright[AB]と:sideways[横]!?',{"layout":{"layoutType":"single","writingMode":"vertical-rl"}},'ja')
base=list(out)
V={"layout":{"layoutType":"single","writingMode":"vertical-rl"}}
for c in base:
    for n,extra in(('v',V),('r',{"direction":"rtl"})):
        if n=='v' and c['key'].split('-')[0] not in('table','text','plain','pad','sides','corners','stripe','icon','corner','label','border','margins','gradient','end','app'): continue
        out.append({**c,"key":n+':'+c['key'],"config":{**c['config'],**extra}})
print('\n'.join(json.dumps(c) for c in out))
