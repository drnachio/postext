#!/usr/bin/env python3
"""Books that change one setting each: every setting of the schema with some
values, in six small books (Latin text, title designs, Japanese across and
down the page, Chinese, Arabic). One JSON case in each line.

    settings.py > cases.jsonl
    node reference.mjs cases.jsonl reference.jsonl

`settings-sample.json` keeps, for one case of each setting that was wrong
once, the values of the 1.x tree that showed it.
"""
import copy
import json
import pathlib

ROOT=pathlib.Path(__file__).resolve().parents[3]
SC=json.load(open(ROOT/'apps/web/public/schemas/postext-config.schema.json'));D=SC['$defs']
def deref(s):
    n=None
    while isinstance(s,dict) and '$ref' in s: n=s['$ref'].split('/')[-1]; s=D[n]
    return s,n
mm=lambda v:{'value':v,'unit':'mm'}; pt=lambda v:{'value':v,'unit':'pt'}; em=lambda v:{'value':v,'unit':'em'}
RED={'hex':'#c02040','model':'hex'}
SKIP={'$schema','debug','htmlViewer','canvasViewer','folio','production','cover','pdfGeneration','epubGeneration','braille','print','contrast','checks','composedViewerLeaf','diagramThemes','colorPalette','customFonts','fontVariations','resourceTypes','frameLooks','pageTemplates','variables','conditions','comics','scoreStyle','scoreStyles','videoStyle','locale','diagrams'}
def values(s,name,key):
    if name=='Dimension' or (name or '').endswith('Dimension'): return [mm(4),em(1.5),pt(0)]
    if name=='ColorValue': return [RED]
    if 'enum' in s: return s['enum'][:12]
    if 'const' in s: return [s['const']]
    t=s.get('type')
    if t=='boolean': return [True,False]
    if t in('number','integer'): return [0,1,3,40]
    if t=='string':
        if key.lower().endswith('fontfamily'): return ['Open Sans','EB Garamond']
        return ['X','{n}. ']
    return None
def leaves(s,path,base,depth=0):
    s,name=deref(s); key=str(path[-1]) if path else ''
    v=values(s,name,key)
    if v is not None:
        for x in v: yield path,x
        return
    for alt in ('anyOf','oneOf','allOf'):
        if alt in s:
            for a in s[alt]: yield from leaves(a,path,base,depth+1)
            return
    if isinstance(s.get('type'),list):
        for t in s['type']:
            if t!='null': yield from leaves({**s,'type':t},path,base,depth+1)
        return
    if 'properties' in s:
        if depth>9: return
        b=base if isinstance(base,dict) else {}
        for k,p in s['properties'].items():
            if k in('id','name','extends','description') or (not path and k in SKIP): continue
            yield from leaves(p,path+[k],b.get(k),depth+1)
        return
    if s.get('type')=='array' and isinstance(base,list):
        for i,b in enumerate(base):
            yield from leaves(s['items'],path+[i],b,depth+1)
def put(c,path,v):
    c=copy.deepcopy(c); o=c
    for a,b in zip(path,path[1:]):
        if isinstance(o,list): o=o[a]
        else:
            if not isinstance(o.get(a),(dict,list)): o[a]={}
            o=o[a]
    if isinstance(o,list): o[path[-1]]=v
    else: o[path[-1]]=v
    return c
W="La composición de un libro reparte el texto en columnas de la misma altura y pone cada figura cerca de las palabras que la nombran. ".strip().split()
def p(n,s=0): return ' '.join(W[(i+s)%len(W)] for i in range(n))+'.'
def pic(id,w=800,h=500,**k): return {'id':id,'kind':'bitmap','typeId':'figure','createdAt':0,'updatedAt':0,'altText':id,'caption':f'Lámina {id}.','bitmap':{'fileId':id+'.png','format':'png','width':w,'height':h},**k}
cl=lambda t,**k:{'content':t,**k}
tb={'id':'t','kind':'table','typeId':'table','createdAt':0,'updatedAt':0,'caption':'Una tabla.','note':'Datos de ayer.','table':{'model':{'headerRowCount':1,'rows':[[cl('Mes',isHeader=True),cl('Agua',isHeader=True)],[cl('Enero'),cl('12,5',align='right')],[cl('Febrero'),cl('8',align='right')]]}}}
def T(t,**k): return {'kind':'text','id':'t','content':t,'overflow':'wrap','fontFamily':'Open Sans','fontSize':pt(14),'lineHeight':1.2,'placement':{'anchor':{'to':'slot','edge':'top-left'},'size':{'width':'fill','height':'auto'}},**k}
LM=f"""# Uno

{p(70)} Véase la :ref{{id="a"}} y la nota.[^a] Una :mark[palabra marcada]{{style="m"}} y :chip[ficha]{{style="c"}}, :span[otra]{{style="s"}} y `código`. Vea el apartado :ref{{id="dos"}} y https://example.org/uno/dos.

## Dos {{#dos}}

{p(90,3)} :index[altura] $a+b=c$ {p(20)}[^b]

- {p(14)}
- {p(20,3)}
  - {p(12,5)}

1. {p(14)}
2. {p(20,3)}

- [ ] {p(6)}
- [x] {p(6)}

> {p(30,4)}

:::callout{{type="n" title="Nota"}}
{p(40,2)}

- {p(9)}
:::

$$E=mc^2$$

{p(60,8)} :ref{{id="t"}}.

:::paragraphs{{style="q"}}
{p(30)}
:::

```js
let a = 1; // uno
if (a > 0) print("dos");
```

### Tres

{p(100,7)}

## Cuatro {{style="h"}}

{p(110,2)} :index[columna] :gls[pie]

:::terms
pie
: Parte baja de la página.
:::

{p(130,9)}

:::exercise{{type="choice"}}
¿Qué es una columna?
- (x) Un bloque
- ( ) Un pie
:::

:::toc
:::

:::index
:::

:::glossary
:::

[^a]: {p(16)}

[^b]: {p(22,6)}
"""
LC={'locale':'es','page':{'sizePreset':'17x24','dpi':96},'layout':{'layoutType':'double'},'bodyText':{'fontFamily':'EB Garamond','hyphenation':{'enabled':True,'locale':'es'}},
 'headings':{'fontFamily':'Open Sans','levels':[{'level':1,'numberingTemplate':'{1}'},{'level':2,'numberingTemplate':'{1}.{2}'},{'level':3}]},
 'headingStyles':[{'id':'h'}],'paragraphStyles':[{'id':'q','textAlign':'right'}],'calloutStyles':[{'id':'n'}],'chipStyles':[{'id':'c'}],'characterStyles':[{'id':'s'}],'markStyles':[{'id':'m'}],
 'header':{'elements':[T('{pageNumber} {chapterTitle}',id='hh')]},
 'tableStyles':[{'id':'x'}],'exerciseStyles':[]}
R=[pic('a',placement={'position':'auto'}),tb]
SM=f"""# Diseño

{p(60)}

:::callout{{type="n" title="Caja"}}
{p(30)}
:::

{p(200,4)} Véase la :ref{{id="a"}}. {p(100)}
"""
SCF={'locale':'es','page':{'sizePreset':'17x24','dpi':96},'layout':{'layoutType':'double'},'bodyText':{'hyphenation':{'enabled':True,'locale':'es'}},
 'headings':{'levels':[{'level':1,'advancedDesign':{'enabled':True,'slot':{'elements':[T('{titleText}'),{'kind':'rule','id':'r','direction':'horizontal','thickness':pt(1),'placement':{'anchor':{'to':'#t','edge':'below'},'size':{'width':'fill'}}},{'kind':'box','id':'b','placement':{'anchor':{'to':'slot','edge':'top-right'},'size':{'width':mm(10),'height':mm(6)}}}]}}}]},
 'calloutStyles':[{'id':'n','titleStyle':{},'design':{'enabled':False}}]}
JT='組版は文字を紙の上に並べる仕事です。「本」には柱、ノンブル、段落があり、読みやすさは行間と字間で決まります。2024年にWebの版も作りました——長い話です……。'
JM=f"""# 序章

{JT*3}

## 第二節

{JT} :ruby[漢字]{{rt="かんじ"}} {JT*2}[^a]

- {JT}
- {JT[:30]}

> {JT}

:::callout{{type="n" title="注意"}}
{JT}
:::

{JT*3}

[^a]: {JT[:40]}
"""
JC={'locale':'ja','page':{'sizePreset':'17x24','dpi':96},'layout':{'layoutType':'double'},'bodyText':{'fontFamily':'Noto Serif JP'},'headings':{'fontFamily':'Noto Sans JP','levels':[{'level':1},{'level':2}]},'calloutStyles':[{'id':'n'}]}
VC=json.loads(json.dumps(JC)); VC['layout']={'layoutType':'single','writingMode':'vertical-rl'}
ZT='排版是把文字安放在纸面上的工作。“书”有天头、地脚、页码和段落，易读与否取决于行距和字距。2024年又做了Web版——说来话长……①②③，（见下）。'
ZM=JM.replace(JT,ZT).replace('序章','序').replace('第二節','第二节').replace(JT[:40],ZT[:40]).replace(JT[:30],ZT[:30])
ZC={**JC,'locale':'zh','bodyText':{'fontFamily':'Noto Serif SC'},'headings':{'fontFamily':'Noto Sans SC','levels':[{'level':1},{'level':2}]}}
AT='يوزع تنضيد الكتاب النص على أعمدة متساوية الارتفاع، ويضع كل صورة قرب الكلمات التي تسميها. قال: «نعم» في 2024. '
AM=f"# مقدمة\n\n{AT*4}[^a]\n\n## فصل\n\n- {AT}\n- {AT}\n\n> {AT}\n\n:::callout{{type=\"n\" title=\"تنبيه\"}}\n{AT*2}\n:::\n\n{AT*5}\n\n[^a]: {AT}\n"
AC={'locale':'ar','page':{'sizePreset':'17x24','dpi':96},'layout':{'layoutType':'double'},'bodyText':{'fontFamily':'Amiri'},'headings':{'fontFamily':'Amiri','levels':[{'level':1},{'level':2}]},'calloutStyles':[{'id':'n'}]}
EA={'cjk','bodyText','headings','unorderedLists','orderedLists','footnotes','layout','typography','numerals','direction','calloutStyles','lineNumbers','page'}
DOCS={'L':(LM,LC,R,None),'S':(SM,SCF,[R[0]],{'headings','calloutStyles','layout'}),'J':(JM,JC,[],EA),'V':(JM,VC,[],EA),'Z':(ZM,ZC,[],EA),'A':(AM,AC,[],EA)}

seen=set()
for doc,(md,cfg,res,only) in DOCS.items():
    print(json.dumps({'key':doc+' base','markdown':md,'config':cfg,'resources':res},ensure_ascii=False))
    for path,v in leaves(SC,[],cfg):
        k=f"{doc} {'.'.join(map(str,path))}={json.dumps(v,ensure_ascii=False)}"
        if only and path[0] not in only or k in seen: continue
        seen.add(k)
        print(json.dumps({'key':k,'markdown':md,'config':put(cfg,path,v),'resources':res},ensure_ascii=False))
