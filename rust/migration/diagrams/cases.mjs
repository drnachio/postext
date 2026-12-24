// Expected values of the 1.x diagrams for crates/diagrams/src/tests.rs.
//
//   node cases.mjs [OUT [EVERY]]
//
// OUT is the folder of the stored cases unless another one is given. The
// stored set draws each source of sources.json once and keeps a hash of its
// SVG. With EVERY, the set is whole: three looks for each source, the SVG
// itself and one of every EVERY sources broken at random. Run it with
// DIAGRAM_CASES=OUT cargo test --release -p postext-diagrams.
// POSTEXT_DIST names another build of packages/postext.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const built = process.env.POSTEXT_DIST ?? fileURLToPath(new URL('../../../packages/postext/dist', import.meta.url));
const { parseDiagram } = await import(`${built}/diagrams/parse.js`);
const { renderDiagram } = await import(`${built}/diagrams/render.js`);
const { resolveDiagramsConfig } = await import(`${built}/defaults/resources/diagrams.js`);

const stored = fileURLToPath(new URL('../../crates/diagrams/tests/cases/', import.meta.url));
const folder = process.argv[2] ?? stored;
const every = Number(process.argv[3] ?? 0);
const sources = JSON.parse(readFileSync(stored + 'sources.json'));
const plain = (v) => JSON.parse(JSON.stringify(v));
const num = (n) => (Math.round(n * 100) / 100).toString();

/** FNV-1a, 64 bits, over UTF-8. */
function hash(text) {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(text)) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16);
}

/** Widths that depend on the letters, the weight and the slope only. */
function measure(text, face) {
  let units = 0;
  for (let i = 0; i < text.length; i++) units += ((text.charCodeAt(i) % 7) + 4) / 12;
  return units * face.size * (face.weight >= 600 ? 1.1 : 1) * (face.italic ? 0.98 : 1);
}

const book={dpi:300,bodyFamily:'EB Garamond',bodySizePx:41.5,monoFamily:'Fira Code',textHex:'#101820',inkHex:'#1f3a93'};
const hex=h=>({hex:h,model:'hex'}),pt=v=>({value:v,unit:'pt'}),em=v=>({value:v,unit:'em'});
const LOOK=[
 {diagrams:{},lang:'en'},{diagrams:{theme:'classic',sourceStyles:'honour'},lang:'es'},{diagrams:{theme:'ink'},lang:'fr',book:{singleInk:'#7a1f3d'}},
 {diagrams:{theme:'blueprint',fit:'natural'},lang:'de'},{diagrams:{theme:'sketch'},lang:'pt-BR'},{diagrams:{theme:'mermaid-forest'},lang:'it'},
 {diagrams:{theme:'mine',node:{radius:em(.4),shadow:true},edge:{routing:'straight',arrowHead:'open'},background:hex('#fafafa'),classes:[{id:'a',node:{fill:'none',stroke:hex('#ff0000'),fontWeight:700}},{id:'big',node:{strokeWidth:pt(2)},edge:{dash:true}}],types:{er:{node:{fill:hex('#eeeeff')}},sequence:{font:{size:em(.7)}}}},
  themes:[{id:'mine',extends:'classic',sketch:false,grid:{step:pt(10)},font:{family:'Lora',size:pt(8)},group:{dash:true,titleAlign:'center'},palette:[hex('#112233'),hex('#ccddee')]}],lang:'ca'},
 {diagrams:{sourceStyles:'ignore'},theme:'dark',lang:'ja'},{diagrams:{print:{minStrokeWidth:pt(1)}},theme:'nope',lang:'ru'},{diagrams:{},lang:'ar'},{diagrams:{},lang:'zh-Hans'},{diagrams:{},lang:'el'},{diagrams:{},lang:'zh-Hant'},{diagrams:{},lang:'ko'},
];
const widths = [900, 420, 1500, 200, 2400];

/** What 1.x reads, or nothing where it throws. */
function read(c) {
  try {
    return parseDiagram(c.source, c.format);
  } catch {
    return undefined;
  }
}

function parsed(c, name) {
  const r = read(c);
  if (!r) return undefined;
  const error = r.error === 'unsupported' ? 'unsupported' : 'unread';
  return { name, ...c, expected: r.ok ? { diagram: plain(r.diagram) } : { error, type: r.type, line: r.line } };
}

function drawn(c, look, width, name) {
  const r = read(c);
  if (!r) return undefined;
  const { diagrams, themes, theme, lang, book: own } = LOOK[look];
  const nodes = r.ok ? r.diagram.model.nodes : undefined;
  let nudge;
  if (nodes && look % 4 === 2) {
    nudge = { gone: { x: 1, y: 1 } };
    if (nodes.length > 1) nudge[nodes[1].id] = { x: 1.5, y: -0.5 };
  }
  const options = { diagrams, themes, book: { ...book, ...own }, theme, width, lang, nudge };
  let e;
  try {
    e = renderDiagram(c.source, c.format, { ...options, diagrams: resolveDiagramsConfig(diagrams, themes), measure });
  } catch (error) {
    console.log('1.x throws', name, error.message);
    return undefined;
  }
  // A group inside itself and a timeline without periods have no size there.
  if (/NaN|Infinity/.test(e.drawing.svg)) return undefined;
  const notices = e.warnings.map((w) => {
    const problem = w.kind.replace(/^diagram(.)/, (_, first) => first.toLowerCase());
    return { problem, name: w.name, line: w.line, text: w.text };
  });
  const boxes = (e.nodes ?? []).map((n) => ({ ...n, x: num(n.x), y: num(n.y), w: num(n.w), h: num(n.h) }));
  const expected = {
    kind: e.kind, alt: e.alt, description: e.description ?? '', notices, nodes: boxes, steps: e.steps ?? 0,
    em: num(e.em ?? 0), minStroke: num(e.minStroke), minText: num(e.minText),
    svg: every ? e.drawing.svg : hash(e.drawing.svg),
  };
  return { name: `${name}-look${look}`, ...c, options, expected: plain(expected) };
}

/** Every source with lines dropped, moved, mixed and broken. */
function broken() {
  let seed=7;const rnd=n=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return Math.floor(seed/4294967296*n);};
  const fz=[];const bits=[' ','"',"'",'[',']','(',')','{','}','|','-->','--','==>','-.->',':',';','%%','<br/>','#quot;','::','~~~','&','@','=','→','ñ','日本','\t',',','.','*','^','<','>','\\n','&amp;','1','%'];
  for(const c of sources)for(let k=0;k<12;k++){let s=c.source;const n=1+rnd(3);for(let i=0;i<n;i++){const L=s.split('\n');const m=rnd(6);const a=rnd(L.length),b=rnd(L.length);
   if(m===0&&L.length>2)L.splice(a,1);else if(m===1)L.splice(a,0,L[b]);else if(m===2)[L[a],L[b]]=[L[b],L[a]];
   else if(m===3){const p=rnd(L[a].length+1);L[a]=L[a].slice(0,p)+bits[rnd(bits.length)]+L[a].slice(p);}
   else if(m===4){const p=rnd(L[a].length+1);L[a]=L[a].slice(0,p)+L[a].slice(p+1+rnd(4));}
   else {const w=L[a].split(' ');const x=L[b].split(' ');w[rnd(w.length)]=x[rnd(x.length)];L[a]=w.join(' ');}
   s=L.join('\n');}
   if(!/[\ud800-\udbff](?![\udc00-\udfff])/.test(s))fz.push({format:c.format,source:s});}
  return fz;
}

const label = (c, i, p) => {
  const r = read(c);
  return `${p}${i}-${c.format}-${r?.ok ? r.diagram.model.kind : 'none'}`;
};
const save = (name, all) => {
  const lines = all.filter(Boolean).map((c) => JSON.stringify(c));
  writeFileSync(`${folder}/${name}.json`, `[\n${lines.join(',\n')}\n]\n`);
  console.log(name, lines.length);
};
mkdirSync(folder, { recursive: true });
save('parsed', sources.map((c, i) => parsed(c, label(c, i, 's'))));
const draw = (k) => (c, i) => drawn(c, (i * 3 + k * 5) % LOOK.length, widths[(i + k) % 5], `${label(c, i, 's')}-${k}`);
const drawings = sources.map(draw(0));
if (every) {
  drawings.push(...sources.map(draw(1)), ...sources.map(draw(2)));
  const fuzz = broken();
  save('fuzzed', fuzz.map((c, i) => parsed(c, label(c, i, 'f'))));
  const some = fuzz.map((c, i) => [c, i]).filter(([, i]) => i % every === 0);
  drawings.push(...some.map(([c, i], n) => drawn(c, n % LOOK.length, widths[n % 5], label(c, i, 'f'))));
}
save('rendered', drawings);
