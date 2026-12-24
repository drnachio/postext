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
base=list(out)
V={"layout":{"layoutType":"single","writingMode":"vertical-rl"}}
for c in base:
    for n,extra in(('v',V),('r',{"direction":"rtl"})):
        if n=='v' and c['key'].split('-')[0] not in('plain','pad','sides','corners','stripe','icon','corner','label','border','margins','gradient','end'): continue
        out.append({**c,"key":n+':'+c['key'],"config":{**c['config'],**extra}})
print('\n'.join(json.dumps(c) for c in out))
