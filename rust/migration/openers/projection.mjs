// Preserve the original page, occupied column height and authored line coordinates.
import {strict as assert} from 'node:assert';
import {openings,p as engine} from './faces.mjs';

const rect=({x,y,width,height})=>{
  assert([x,y,width,height].every(Number.isFinite),'nonfinite frame');
  return {x,y,width,height};
};
const span=b=>b.sourceStart==null?null:[b.sourceStart,b.sourceEnd];
const line=l=>({text:l.text,source:span(l),frame:rect(l.bbox),baseline:l.baseline,hyphen:!!l.hyphenated});
export function project(doc){
  const pages=[],columns=[],heads=[],body=[],slots=[],beside=[];
  for(const p of doc.pages){
    const page=p.index;
    pages.push([page,p.pageLabel,!!p.composed]);
    if(p.composed)continue;
    for(const c of p.columns){
      const column=c.index;
      columns.push([page,column,rect(c.bbox),c.bbox.height-c.availableHeight]);
      for(const b of c.blocks){
        if(b.type==='heading'){
          heads.push({page,column,level:b.headingLevel,hidden:!!b.hidden,
            source:span(b),frame:rect(b.bbox),lines:b.lines.map(line)});
        }else if(!b.hidden&&(b.type==='paragraph'||b.type==='listItem')){
          for(const l of b.lines)body.push([page,column,b.type,line(l)]);
        }
      }
    }
    // Text of the boxes that stand outside the flow, such as those of a
    // side column.
    for(const b of p.floats??[]){
      if(b.hidden||b.containerId==null||b.footnoteNote)continue;
      if(b.type==='heading'||b.type==='paragraph'||b.type==='listItem'){
        for(const l of b.lines)beside.push([page,b.type,line(l)]);
      }
    }
  }
  for(const {page,column,owner,level,style,advanced,slot,block}of openings(doc)){
    if(doc.pages[page].composed)continue;
    const marks=slot.blocks.map(b=>({
      kind:b.kind,id:b.elementId,frame:rect(b.bbox),source:span(b),
      ...(b.kind==='image'?{file:b.fileId,alt:b.altText??null,crop:b.crop??null}:{}),
      ...(b.href?{href:b.href}:{}),
      ink:b.color??b.box?.backgroundColor??null,
      lines:(b.lines??[]).map(l=>[l.text,l.xOffset,l.baselineY,l.width])
    }));
    slots.push({page,column,level,style:style??null,owner,advanced,
      source:span(block),frame:rect(slot.bbox),marks});
  }
  const warnings=[...(doc.warnings??[]).map(w=>w.code??String(w)),...(doc.contentWarnings??[]).filter(w=>w.kind==="diagram").map(w=>w.kind)];
  const design=doc.pages.flatMap(designed);
  const surfaces=doc.pages.flatMap(p=>painted(p,openings(doc)));
  const labels=doc.pages.flatMap(lettered);
  return {pages,columns,heads,body,slots,...(beside.length?{beside}:{}),...(design.length?{design}:{}),...(surfaces.length?{surfaces}:{}),...(labels.length?{labels}:{}),warnings};
}

// The surface of every box: its inks with one border and one radius, or the
// paths it is made of. A stripe with a round corner only says that it is cut.
function painted(p,slots){
  const rows=[];
  const box=(owner,r,style,clip)=>{
    if(!style||r.width<=0||r.height<=0)return;
    if(engine.boxNeedsShape(style)||style.backgroundGradient){
      return paths(owner,engine.boxStylePathBlocks(r.x,r.y,r.width,r.height,style));
    }
    const least=Math.min(r.width,r.height),line=style.borderColor&&plain(style.borderColor)[1]>0?style.borderWidthPx:0;
    const full=line>0&&line>=least,fill=full?style.borderColor:style.backgroundColor;
    const inks=[fill&&plain(fill)[1]>0?fill.toLowerCase():'',line>0&&!full?style.borderColor.toLowerCase():''];
    if(!inks.join(''))return;
    const [w,h]=[r.width,r.height],c=clip?.radii,cut=c&&(
      w<clip.width?(r.x===clip.x?c[0]+c[3]:c[1]+c[2]):c[0]+c[1])>0;
    rows.push([p.index,owner,inks.join(' ')+(cut?' cut':''),r.x,r.y,w,h,...cut?[]:[inks[1]?line:0,Math.max(0,Math.min(style.borderRadiusPx,least/2))]]);
  };
  const paths=(owner,list)=>{
    for(const b of list){
      const [look,...numbers]=vector(b,b.bbox);
      rows.push([p.index,owner,look,...numbers,extent(b.subpaths)]);
    }
  };
  const slot=(owner,s)=>{
    for(const b of s?.blocks??[]){
      if(b.kind==='path'&&b.boxPart)paths(owner,[b]);
      else if(b.kind==='box'||b.kind==='text'&&b.lines.some(l=>l.text))box(owner,b.bbox,b.box??null,b.clip);
    }
  };
  // The words and the icon of a label tab, and every picture that a box draws.
  const icons=s=>{
    for(const b of s?.blocks??[]){
      const r=b.bbox;
      // 1.x stretches an upright picture that is not square in vertical text.
      if(b.kind==='image'){if(p.flow?.writingMode!=='vertical-rl'||Math.abs(r.width-r.height)<0.01)rows.push([p.index,'icon',`${b.fileId} ${b.tint?.toLowerCase()??''}`,r.x,r.y,r.width,r.height]);}
      else if(b.kind==='text'&&words(b))for(const l of b.lines)rows.push([p.index,'tab',l.text,r.x+l.xOffset,l.baselineY,l.width,0]);
      else if(b.kind==='path'&&b.drawnIcon){
        const inner=b.subpaths[1]&&Math.min(...b.subpaths[1].map(o=>o.y).filter(Number.isFinite));
        rows.push([p.index,'icon',`shape ${b.fill.toLowerCase()}`,r.x,r.y,r.width,r.height,inner==null?r.height/2:inner-r.y]);
      }else if(b.kind==='text'&&beside(b,s.blocks))for(const l of b.lines){
        const [,weight,size]=/^(?:(\d+) )?([\d.]+)px/.exec(b.fontString);
        rows.push([p.index,'icon',`${l.text} ${b.color.toLowerCase()} ${weight??400} ${Math.round(size)}`,r.x+l.xOffset,l.baselineY,l.width,0]);
      }
    }
  };
  for(const s of [p.header,p.footer,p.composed?.decoration])slot('sheet',s);
  for(const {page,slot:s}of slots)if(page===p.index)slot('heading',s);
  for(const b of [...p.floats??[],...p.columns.flatMap(c=>c.blocks),...(p.composed?.frames??[]).flatMap(f=>f.facingBlocks??[])]){
    if(b.type==='callout'&&!b.hidden){slot('box',b.designOverlay);icons(b.designOverlay);}
  }
  return ordered(rows);
}

// The words on the pictures, on the sheet: the lines of each label, what it
// stands on, the outline of its letters and its leader.
function lettered(p){
  const rows=[];
  const sheet=([x,y])=>{const q=engine.flowToPage(p,x,y);return [q.x,q.y];};
  const visit=(b,frame)=>{
    const o=b.resourceBlock;
    if(b.hidden||!o?.labels)return;
    const t=o.rotation,[x,y]=t?[o.bodyRect.x,o.bodyRect.y]:[b.bbox.x+o.bodyRect.x,b.bbox.y+o.bodyRect.y];
    const turn=([x,y])=>!t?[x,y]:t.direction==='ccw'?[t.originX+y,t.originY-x]:[t.originX-y,t.originY+x];
    const laid=q=>sheet(frame(turn(q)));
    const move=path=>path.map(c=>{
      const out={...c};
      for(const [i,j]of [['x','y'],['x1','y1'],['x2','y2']])if(i in c)[out[i],out[j]]=laid([c[i],c[j]]);
      return out;
    });
    const area=paths=>Object.values(hull(paths.map(move)));
    o.labels.forEach((label,i)=>{
      const l=label.layout;
      if(!l)return rows.push([p.index,o.resource.id,i,null]);
      const m=engine.figureLabelMatrix(l,x,y);
      const own=r=>area([[[0,0],[1,0],[0,1],[1,1]].map(([u,v])=>{
        const [a,b]=[r.x+u*r.width,r.y+v*r.height];
        return {op:'L',x:m[0]*a+m[2]*b+m[4],y:m[1]*a+m[3]*b+m[5]};
      })]);
      const plate=l.background,line=engine.figureLabelLeaderPath(l,x,y);
      const leader=!line?[]:[line,...(line.markers??[]).map(marker)].map(s=>[vector({...s,subpaths:[]},line.bbox)[0],...area(s.subpaths),...vector(s,line.bbox).slice(5)]);
      rows.push([p.index,o.resource.id,i,l.scale??1,!!l.overflow,l.lines.map(q=>[q.text,...own(q.bbox)]),
        plate?[plate.color?.toLowerCase()??null,plate.border?.color.toLowerCase()??null,plate.border?.widthPx??0,plate.radiusPx??0,...own(plate.rect)]:null,
        l.halo?[l.halo.color.toLowerCase(),l.halo.widthPx]:null,leader]);
    });
  };
  const same=q=>q,done=new Set();
  for(const f of p.composed?.frames??[]){
    const m=engine.frameMatrix(f)??[1,0,0,1,0,0],to=([x,y])=>[m[0]*x+m[2]*y+m[4],m[1]*x+m[3]*y+m[5]];
    const own=f.facingBlocks??[...p.floats??[],...p.columns.flatMap(c=>c.blocks)].filter(b=>f.blockIds.includes(b.id));
    for(const b of own){done.add(b);visit(b,to);}
  }
  for(const b of [...p.floats??[],...p.columns.flatMap(c=>c.blocks)])if(!done.has(b))visit(b,same);
  // A half of a spread copies the labels of the other half off its sheet.
  const seen=r=>!r[5]?.length||r[5].some(q=>q[1]<p.width&&q[1]+q[3]>0);
  return rows.filter(seen).map(r=>[[r[1],r[2],Math.round(r[5]?.[0]?.[2]??0)].join(' '),r]).sort((a,b)=>a[0]<b[0]?-1:a[0]>b[0]?1:0).map(r=>r[1]);
}

// Only the words of a label tab stand in the middle of its height, past a
// padding if it has one. A title of 1.2 lines has its baseline at the same distance.
const size=b=>parseFloat(/([\d.]+)px/.exec(b.fontString)[1]);
const words=b=>!b.artifact&&!b.elementId&&b.lines.length===1&&(b.lines[0].xOffset>0||Math.abs(b.lines[0].width-b.bbox.width)<0.01)&&
  Math.abs(b.lines[0].baselineY-b.bbox.y-b.bbox.height/2-size(b)*0.36)<1e-6;

// The character of a label tab stands on the height of its words.
const beside=(b,all)=>b.artifact&&!b.elementId&&all.some(t=>
  t.kind==='text'&&!t.artifact&&t.bbox.y===b.bbox.y&&t.bbox.height===b.bbox.height);

// Two engines paint boxes that are apart in another order.
export function ordered(rows){
  const key=r=>[r[1],...[4,3,6,5].map(i=>String(Math.round(r[i]*4)+1e6)),r[2]].join(' ');
  return rows.map(r=>[key(r),r]).sort((a,b)=>a[0]<b[0]?-1:a[0]>b[0]?1:0).map(r=>r[1]);
}

// The area inside some paths, with eight straight pieces for a curve.
function extent(paths){
  let area=0;
  for(const path of paths){
    let from=null,first=null;
    const to=q=>{area+=(from.x*q.y-q.x*from.y)/2;from=q;};
    for(const c of path){
      if(c.op==='M')first=from={x:c.x,y:c.y};
      else if(c.op==='Z')to(first);
      else if(c.op==='L')to({x:c.x,y:c.y});
      else{
        const a=from,n=8,[p,q]=c.op==='C'?[{x:c.x1,y:c.y1},{x:c.x2,y:c.y2}]:[c,c];
        for(let i=1;i<=n;i++){
          const t=i/n,u=1-t,at=k=>u*u*u*a[k]+3*u*u*t*p[k]+3*u*t*t*q[k]+t*t*t*c[k];
          to({x:at('x'),y:at('y')});
        }
      }
    }
    if(first)to(first);
  }
  return Math.abs(area);
}

// What the running heads, the feet and the page templates draw on the sheet,
// in the order in which it is painted.
function designed(p){
  const rows=[];
  for(const [slot,design]of [['header',p.header],['footer',p.footer],['template',p.composed?.decoration]]){
    for(const b of design?.blocks??[]){
      // A text without a word draws nothing.
      if(b.artifact||b.kind==='text'&&!b.lines.some(l=>l.text))continue;
      const lines=b.kind.startsWith('path')?(b.items??[b,...(b.markers??[]).map(marker)]).map(s=>vector(s,b.bbox)):(b.lines??[]).map(l=>b.vertical
        ?[l.text,b.bbox.x+b.bbox.width-l.baselineY,b.bbox.y+l.xOffset,l.width]
        :[l.text,b.bbox.x+l.xOffset,l.baselineY,l.width]);
      const one=b.items?.length===1?b.items[0]:b;
      const ink=b.markers?null:b.color??b.box?.backgroundColor??one.stroke?.color??one.fill??null;
      rows.push([p.index,slot+(b.over?' over':''),b.kind.replace('Group',''),b.elementId??null,rect(b.bbox),b.kind==='image'?b.fileId:plain(ink)[0]??null,lines,...mixed(b),
        ...(b.slices?[b.slices.map(s=>[rect(b.upright&&b.vertical?{...s.dst}:s.dst),rect(s.src)])]:[])]);
    }
  }
  // The holes of the leaf with the distance that text keeps, the shape of the
  // leaf and the relief dies.
  const leaf=(kind,id,path,more)=>rows.push([p.index,'leaf',kind,id,hull([path.flat()]),null,more]);
  p.dieCut?.holes.forEach((path,i)=>leaf('hole',p.dieCut.sources[i],path,[p.dieCut.wrapGapPx[i]]));
  if(p.dieCut?.outline)leaf('outline',null,p.dieCut.outline,[]);
  for(const plate of p.plates??[])leaf(plate.process,plate.source,plate.paths.flat(),[]);
  return rows;
}

// The mark at the end of a connector as a path of its own.
function marker(m){
  const s=m.sizePx,width=m.widthPx>0?m.widthPx:s/10,dx=Math.cos(m.angle),dy=Math.sin(m.angle);
  const poly=(...points)=>[points.map(([x,y],i)=>({op:i?'L':'M',x,y}))];
  const disc=r=>poly([m.x-r,m.y-r],[m.x+r,m.y+r]);
  const pen=widthPx=>({stroke:{color:m.color,widthPx}});
  if(m.kind==='dot')return {subpaths:disc(s/2),fill:m.color};
  if(m.kind==='ring')return {subpaths:disc(Math.max(0,(s-Math.min(width,s))/2)),...pen(Math.min(width,s))};
  if(m.kind==='bar')return {subpaths:poly([m.x-dy*s/2,m.y+dx*s/2],[m.x+dy*s/2,m.y-dx*s/2]),...pen(width)};
  const [bx,by,h]=[m.x-dx*s,m.y-dy*s,.35*s];
  return {subpaths:poly([m.x,m.y],[bx-dy*h,by+dx*h],[bx+dy*h,by-dx*h]),fill:m.color};
}

// A colour without its opacity, and that opacity.
function plain(c){
  const hex=c?.toLowerCase();
  return hex?.length===9?[hex.slice(0,7),parseInt(hex.slice(7),16)/255]:[hex,1];
}

// The inks of a path: its fill, the ends of its gradient and its line.
function vector(s,box){
  const g=s.fillGradient,x=v=>box.x+v*box.width,y=v=>box.y+v*box.height;
  const ends=!g?[]:g.kind==='linear'?[x(g.x0),y(g.y0),x(g.x1),y(g.y1)]:[x(g.cx),y(g.cy),x(g.fx),y(g.fy),g.r*Math.max(box.width,box.height,1)];
  const [line,seen]=plain(s.stroke?.color),[solid,full]=plain(s.fill);
  const pen=s.stroke&&s.stroke.widthPx>0?[line,s.stroke.widthPx,(s.stroke.dash??[]).length?s.stroke.cap??'butt':'line']:[];
  const look=[(s.fillOpacity??1)*full,(s.stroke?.opacity??1)*seen,s.opacity??1].map(v=>v.toFixed(2)).join(' ');
  const inks=g?g.stops.map(t=>`${t.color.toLowerCase()} ${t.offset.toFixed(3)}`).join():solid??'';
  return [`${inks} ${s.fillRule??'nonzero'} ${s.blendMode??'normal'} ${look}`,...Object.values(hull(s.subpaths)),...ends,...pen];
}

// How an element is mixed with the page.
function mixed(b){
  const c=b.compositing;
  if(!c)return [];
  const look=`${(c.opacity??1).toFixed(2)} ${c.blendMode??'normal'} ${c.rotateDeg??0} ${c.maskGradient?.kind??''}`;
  return [[look,...c.clipPath?Object.values(hull(c.clipPath.subpaths)):[]]];
}

// The box of the points of some paths, control points included.
function hull(paths){
  const points=paths.flat().flatMap(c=>c.op==='Z'?[]:[[c.x1??c.x,c.y1??c.y],[c.x2??c.x,c.y2??c.y],[c.x,c.y]]);
  const [xs,ys]=[0,1].map(i=>points.map(p=>p[i]));
  const [x,y]=[Math.min(...xs),Math.min(...ys)];
  return {x,y,width:Math.max(...xs)-x,height:Math.max(...ys)-y};
}

// Where everything that is not running text stands, by page and position:
// pictures and tables with their captions, boxes and their drawings, comic
// panels and balloons, formulas, scores, code and the notes at the foot.
export function drawn(doc){
  const rows=[];
  for(const p of doc.pages){
    const put=(kind,r,text='')=>rows.push([p.index,kind,rect(r),text]);
    const cut=p.dieCut;
    cut?.holes.forEach((h,i)=>put('hole',hull([h]),`${cut.sources[i]} ${cut.wrapGapPx[i].toFixed(2)}`));
    if(cut?.outline)put('leaf',hull(cut.outline));
    if(p.paper){
      const {type,finish,texture,textureStrength,grammage,bulk,shade,showThrough}=p.paper;
      const stock=[type,finish,texture,textureStrength,grammage,bulk,shade?.hex,showThrough];
      put('paper',{x:0,y:0,width:p.width,height:p.height},stock.map(v=>v??'').join('|'));
    }
    if(p.composed)continue;
    const comic=(c,x=0,y=0)=>{
      const at=r=>({...r,x:r.x+x,y:r.y+y});
      for(const v of c.panels)put('panel',at(v.bbox));
      for(const v of c.balloons)put('balloon',at(v.bbox));
    };
    if(p.comic)comic(p.comic);
    for(const b of [...p.floats??[],...p.columns.flatMap(c=>c.blocks)]){
      if(b.hidden)continue;
      const inked=(l,turn=q=>q)=>{
        const x=l.bbox.x,y=l.baseline;
        for(const h of l.highlights??[])put('band',turn({x:x+h.x,y:y+h.y,width:h.width,height:h.height}));
        for(const u of l.linkUnderlines??[])put('link',turn({x:x+u.x,y:y+u.y-u.thickness/2,width:u.length,height:u.thickness}));
        for(const m of l.marks??[]){
          const line=m.length!==undefined;
          const half=m.kind==='wavy'?(m.amplitude+m.thickness)/2:m.kind==='double'?(m.gap+m.thickness)/2:line&&m.kind!=='dotted'?m.thickness/2:m.size/2;
          put('mark',turn(line?{x:x+m.x,y:y+m.y-half,width:m.length,height:2*half}:{x:x+m.x-half,y:y+m.y-half,width:2*half,height:2*half}));
        }
      };
      if(!b.resourceBlock)for(const l of b.lines)inked(l);
      const lines=kind=>{
        for(const l of b.lines){
          // The marks of a listing are no part of its text; the indent of a
          // line that goes on is.
          const marks=kind==='code'?l.segments.filter((s,i)=>(s.inserted||s.conum)&&!(l.codeLine?.continued&&i===0)).reduce((n,s)=>n+s.width,0):0;
          put(kind,{...l.bbox,width:l.bbox.width-marks},l.text);
        }
      };
      if(b.comic)comic(b.comic,b.bbox.x,b.bbox.y);
      else if(b.resourceBlock){
        const o=b.resourceBlock,r=o.bodyRect,t=o.rotation;
        // A turned object keeps its measures upright, from a corner of its own.
        const turn=q=>t.direction==='ccw'
          ?{x:t.originX+q.y,y:t.originY-q.x-q.width,width:q.height,height:q.width}
          :{x:t.originX-q.y-q.height,y:t.originY+q.x,width:q.height,height:q.width};
        for(const l of [...o.captionLines,...o.noteLines??[],...(o.table?.cells??[]).flatMap(c=>c.lines)])inked(l,t?turn:undefined);
        const kind=o.kind==='table'?'table':'picture';
        put(kind,t?turn(r):{...r,x:b.bbox.x+r.x,y:b.bbox.y+r.y});
        for(const l of [...o.captionLines,...o.noteLines??[]])put('caption',t?turn(l.bbox):l.bbox,l.text);
        if(o.table?.frameRadii)put('round',t?turn(r):{...r,x:b.bbox.x+r.x,y:b.bbox.y+r.y},o.table.frameRadii.join(' '));
        for(const c of o.table?.cells??[]){
          put('cell',t?turn(c.rect):c.rect,c.lines.map(l=>l.text).join('\n'));
        }
      }else if(b.type==='callout'){
        // 1.x wraps a wide drawing, and the text of a panel without a cell, in
        // a box of its own, which shows nothing.
        if(!['__postext-span-embed','__postext-frame'].includes(b.callout?.styleId))put('box',b.bbox);
        // "Continued", in the lower half: a repeated title is above it.
        for(const t of b.designOverlay?.blocks??[])
          if(t.artifact&&!beside(t,b.designOverlay.blocks)&&t.bbox.y>b.bbox.y+b.bbox.height/2)
            for(const l of t.lines)put('onward',{x:t.bbox.x+l.xOffset,y:l.baselineY,width:l.width,height:0},l.text);
      }
      else if(b.type==='mathDisplay')put('formula',b.bbox);
      else if(b.type==='score'){
        // The room of a system can be deeper than its notes.
        put('score',{...b.bbox,height:b.lines[0]?.bbox.height??b.bbox.height});
      }
      else if(b.footnoteNote){
        // Notes gathered after a chapter are paragraphs of its flow.
        if(doc.config.footnotes?.placement!=='chapterEnd')lines('note');
      }
      else if(b.type==='code'||b.type==='blockquote')lines(b.type);
    }
  }
  const order=([page,kind,r])=>[page,kind,Math.round(r.y),Math.round(r.x)];
  return rows.map(r=>[order(r),r]).sort(([a],[b])=>{
    for(let i=0;i<4;i++)if(a[i]!==b[i])return a[i]<b[i]?-1:1;
    return 0;
  }).map(([,r])=>r);
}
