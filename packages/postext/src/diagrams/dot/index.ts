// Graphviz DOT (#1969): `graph` and `digraph`, nodes, edges (chains and
// `{a b}` sets), node, edge and graph defaults, the label / shape / style
// attribute subset and `cluster` subgraphs, read into the flowchart model
// and drawn by the same layered layout. Colours are source styles (the
// book's `sourceStyles` decides); layout attributes the book's layout
// decides (`rank`, `splines`, `nodesep` …) are reported as left out.
import type { EdgeEnd, GraphEdge, GraphGroup, GraphModel, GraphNode, NodeShape, ParsedDiagram, SourceStyle } from '../model.js';
import { dotTokens, htmlLabelText, type DotToken } from './tokens.js';

export type DotParse =
  | { ok: true; diagram: ParsedDiagram }
  | { ok: false; error: 'empty' | 'unknown'; line?: number };

type Attrs = Record<string, { value: string; html?: boolean; line: number }>;

const SHAPES: Record<string, NodeShape> = {
  box: 'rect', rect: 'rect', rectangle: 'rect', square: 'rect', box3d: 'rect', msquare: 'rect', plaintext: 'rect', plain: 'rect', none: 'rect', underline: 'rect',
  ellipse: 'ellipse', oval: 'ellipse', egg: 'ellipse', circle: 'circle', doublecircle: 'doubleCircle', point: 'start',
  diamond: 'diamond', mdiamond: 'diamond', hexagon: 'hexagon', octagon: 'hexagon', doubleoctagon: 'hexagon',
  parallelogram: 'parallelogram', trapezium: 'trapezoid', invtrapezium: 'trapezoidAlt', cylinder: 'cylinder',
  note: 'note', folder: 'subroutine', tab: 'subroutine', component: 'subroutine',
  record: 'rect', mrecord: 'round',
};

const ENDS: Record<string, EdgeEnd> = {
  normal: 'arrow', inv: 'arrow', vee: 'openArrow', open: 'openArrow', empty: 'triangle', onormal: 'triangle', invempty: 'triangle',
  dot: 'circle', odot: 'circle', invdot: 'circle', diamond: 'diamond', odiamond: 'openDiamond', ediamond: 'openDiamond',
  tee: 'cross', box: 'arrow', crow: 'many', none: 'none',
};

/** Attributes the drawing takes from the source. */
const READ = new Set(['label', 'shape', 'style', 'color', 'fillcolor', 'fontcolor', 'penwidth', 'url', 'href', 'tooltip', 'class', 'xlabel',
  'dir', 'arrowhead', 'arrowtail', 'headlabel', 'taillabel', 'minlen', 'rankdir', 'id']);
/** Look attributes the book's diagram style sets: dropped with a
 *  `styleIgnored` warning, as colours are. */
const LOOK = new Set(['fontname', 'fontsize', 'bgcolor', 'labelfontsize', 'labelfontcolor', 'labelfontname', 'arrowsize', 'fixedsize', 'width', 'height', 'margin', 'pad', 'peripheries', 'gradientangle', 'pencolor', 'fontpath', 'dpi', 'size', 'ratio', 'labelloc', 'labeljust', 'labelangle', 'labeldistance', 'charset', 'outputorder', 'center']);

/** A record label without its port names (`<f0>`): everything from a `<`
 *  to the next `>` goes, and a `<` or `>` left unpaired too. */
function dropPorts(s: string): string {
  let out = '';
  let inPort = false;
  for (const ch of s) {
    if (ch === '<') inPort = true;
    else if (ch === '>') inPort = false;
    else if (!inPort) out += ch;
  }
  return out;
}

/** A record label (`{<f0> a | b}`) as lines. */
const recordText = (s: string): string => dropPorts(s).replace(/[{}]/g, '').split('|').map((p) => p.trim()).filter(Boolean).join('\n');

export function parseDot(source: string): DotParse {
  const toks = dotTokens(source);
  if (toks.length === 0) return { ok: false, error: 'empty' };
  let i = 0;
  const peek = (k = 0): DotToken | undefined => toks[i + k];
  const kw = (t: DotToken | undefined, word: string) => t?.type === 'id' && !t.quoted && t.value.toLowerCase() === word;
  if (kw(peek(), 'strict')) i++;
  const head = peek();
  if (!kw(head, 'graph') && !kw(head, 'digraph')) return { ok: false, error: 'unknown', ...(head ? { line: head.line } : {}) };
  const directed = kw(head, 'digraph');
  i++;
  let graphName = '';
  if (peek()?.type === 'id') graphName = toks[i++]!.value;
  if (peek()?.type !== '{') return { ok: false, error: 'unknown', line: peek()?.line ?? head!.line };
  i++;

  const model: GraphModel = { kind: 'flowchart', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const skipped: Array<{ line: number; text: string }> = [];
  const ignored: string[] = [];
  const nodes = new Map<string, GraphNode>();
  let title: string | undefined;
  let order = 0;

  const skip = (line: number, text: string) => { if (!skipped.some((s) => s.line === line && s.text === text)) skipped.push({ line, text }); };
  const ignore = (name: string) => { if (!ignored.includes(name)) ignored.push(name); };
  /** Sort an attribute: read, a look the book sets, or left out. */
  const sortAttr = (k: string, v: { value: string; line: number }): boolean => {
    const key = k.toLowerCase();
    if (READ.has(key)) return true;
    if (LOOK.has(key)) ignore(key);
    else skip(v.line, `${k}=${v.value}`);
    return false;
  };

  const attrList = (): Attrs => {
    const out: Attrs = {};
    while (peek()?.type === '[') {
      i++;
      while (i < toks.length && peek()!.type !== ']') {
        const k = peek()!;
        if (k.type === ',' || k.type === ';') { i++; continue; }
        if (k.type === 'id' && peek(1)?.type === '=' && peek(2)?.type === 'id') {
          const v = toks[i + 2]!;
          out[k.value] = { value: v.value, ...(v.html ? { html: true } : {}), line: k.line };
          i += 3;
          continue;
        }
        if (k.type === 'id') { out[k.value] = { value: 'true', line: k.line }; i++; continue; }
        skip(k.line, k.value);
        i++;
      }
      i++;
    }
    return out;
  };

  const style = (a: Attrs, forEdge: boolean): SourceStyle | undefined => {
    const s: SourceStyle = {};
    const styles = (a.style?.value ?? '').toLowerCase().split(/[\s,]+/).filter(Boolean);
    if (a.color) s.stroke = a.color.value;
    if (a.fillcolor) s.fill = a.fillcolor.value;
    else if (styles.includes('filled') && a.color) s.fill = a.color.value;
    if (a.fontcolor) s.color = a.fontcolor.value;
    if (a.penwidth && Number.isFinite(Number(a.penwidth.value))) s.strokeWidth = Number(a.penwidth.value);
    if (!forEdge && (styles.includes('dashed') || styles.includes('dotted'))) s.dash = true;
    if (styles.includes('bold') && !forEdge) s.strokeWidth = Math.max(s.strokeWidth ?? 0, 2);
    return Object.keys(s).length ? s : undefined;
  };

  const labelOf = (a: Attrs, id: string, shape: string | undefined): string => {
    const l = a.label;
    if (!l) return id;
    if (l.html) return htmlLabelText(l.value);
    let text = l.value.replace(/\\N/g, id).replace(/\\G/g, graphName);
    if (shape === 'record' || shape === 'mrecord') text = recordText(text);
    return text.replace(/\\(.)/g, '$1').trim();
  };

  const applyNode = (n: GraphNode, a: Attrs) => {
    for (const [k, v] of Object.entries(a)) sortAttr(k, v);
    const shapeName = a.shape?.value.toLowerCase();
    if (shapeName !== undefined) {
      const shape = SHAPES[shapeName];
      if (shape) n.shape = shape;
      else { n.shape = 'rect'; skip(a.shape!.line, `shape=${a.shape!.value}`); }
    }
    const styles = (a.style?.value ?? '').toLowerCase();
    if (/\brounded\b/.test(styles) && n.shape === 'rect') n.shape = 'round';
    if (/\binvis\b/.test(styles)) skip(a.style!.line, `style=${a.style!.value}`);
    if (a.label || a.shape) n.label = labelOf(a, n.id, shapeName);
    const s = style(a, false);
    if (s) n.style = { ...(n.style ?? {}), ...s };
    if (a.URL ?? a.url ?? a.href) n.link = (a.URL ?? a.url ?? a.href)!.value;
    if (a.tooltip) n.tooltip = a.tooltip.value;
    if (a.class) n.classes.push(...a.class.value.split(/\s+/).filter(Boolean));
    if (a.xlabel && !a.label) n.label = a.xlabel.value;
  };

  const node = (id: string, defaults: Attrs, group: string | undefined): GraphNode => {
    let n = nodes.get(id);
    if (!n) {
      n = { id, label: id, shape: 'ellipse', classes: [], order: order++, ...(group ? { group } : {}) };
      nodes.set(id, n);
      model.nodes.push(n);
      applyNode(n, defaults);
    } else if (group && !n.group) n.group = group;
    return n;
  };

  const edge = (from: string, to: string, a: Attrs) => {
    for (const [k, v] of Object.entries(a)) sortAttr(k, v);
    const styles = (a.style?.value ?? '').toLowerCase();
    const dir = (a.dir?.value ?? (directed ? 'forward' : 'none')).toLowerCase();
    let start: EdgeEnd = dir === 'back' || dir === 'both' ? 'arrow' : 'none';
    let end: EdgeEnd = dir === 'forward' || dir === 'both' ? 'arrow' : 'none';
    if (a.arrowhead && end !== 'none') end = ENDS[a.arrowhead.value.toLowerCase()] ?? 'arrow';
    if (a.arrowtail && start !== 'none') start = ENDS[a.arrowtail.value.toLowerCase()] ?? 'arrow';
    const e: GraphEdge = {
      from, to,
      line: /\binvis\b/.test(styles) ? 'invisible' : /\b(dashed|dotted)\b/.test(styles) ? 'dotted' : /\bbold\b/.test(styles) ? 'thick' : 'solid',
      start, end,
      minLen: Math.max(1, Math.min(6, Math.round(Number(a.minlen?.value ?? 1)) || 1)),
      classes: a.class ? a.class.value.split(/\s+/).filter(Boolean) : [],
      order: model.edges.length,
    };
    const label = a.label ?? a.xlabel;
    if (label) e.label = label.html ? htmlLabelText(label.value) : label.value.replace(/\\(.)/g, '$1');
    if (a.taillabel) e.startLabel = a.taillabel.value;
    if (a.headlabel) e.endLabel = a.headlabel.value;
    const s = style(a, true);
    if (s) e.style = s;
    model.edges.push(e);
  };

  const graphAttr = (k: string, v: { value: string; html?: boolean; line: number }, group: GraphGroup | undefined) => {
    const key = k.toLowerCase();
    if (key === 'label') {
      const text = v.html ? htmlLabelText(v.value) : v.value.replace(/\\(.)/g, '$1');
      if (group) group.label = text;
      else title = text;
      return;
    }
    if (key === 'rankdir' && !group) {
      const d = v.value.toUpperCase();
      if (d === 'TB' || d === 'LR' || d === 'BT' || d === 'RL') model.direction = d;
      return;
    }
    if (key === 'color' || key === 'fillcolor' || key === 'style' || key === 'fontcolor' || key === 'pencolor') {
      if (group) {
        const s = style({ [key]: v }, false);
        if (s) group.style = { ...(group.style ?? {}), ...s };
      } else ignore(key);
      return;
    }
    if (key === 'class' && group) { group.classes.push(...v.value.split(/\s+/).filter(Boolean)); return; }
    if (LOOK.has(key)) { ignore(key); return; }
    skip(v.line, `${k}=${v.value}`);
  };

  /** A statement list up to its `}`; the node and edge defaults of the
   *  scope; the cluster it is in. */
  const stmtList = (nodeDefaults: Attrs, edgeDefaults: Attrs, group: GraphGroup | undefined): void => {
    let nd = { ...nodeDefaults };
    let ed = { ...edgeDefaults };
    while (i < toks.length && peek()!.type !== '}') {
      const t = peek()!;
      if (t.type === ';' || t.type === ',') { i++; continue; }
      if (kw(t, 'node') || kw(t, 'edge') || (kw(t, 'graph') && peek(1)?.type === '[')) {
        i++;
        const a = attrList();
        if (kw(t, 'node')) nd = { ...nd, ...a };
        else if (kw(t, 'edge')) ed = { ...ed, ...a };
        else for (const [k, v] of Object.entries(a)) graphAttr(k, v, group);
        continue;
      }
      if (t.type === 'id' && peek(1)?.type === '=' && peek(2)?.type === 'id') {
        const v = toks[i + 2]!;
        graphAttr(t.value, { value: v.value, ...(v.html ? { html: true } : {}), line: t.line }, group);
        i += 3;
        continue;
      }
      // An edge chain or a node: operands are node ids or `{…}` sets.
      const operand = (): string[] | undefined => {
        const o = peek();
        if (!o) return undefined;
        if (kw(o, 'subgraph') || o.type === '{') return subgraph(nd, ed, group);
        if (o.type !== 'id') return undefined;
        i++;
        if (peek()?.type === ':') {
          // Ports name a side or a record field: the edge meets the node.
          skip(o.line, `${o.value}:${peek(1)?.value ?? ''}`);
          i += 2;
          if (peek()?.type === ':') i += 2;
        }
        return [o.value];
      };
      const first = operand();
      if (!first) { skip(t.line, t.value); i++; continue; }
      const chain: string[][] = [first];
      while (peek()?.type === 'op') {
        const op = toks[i++]!;
        if ((op.value === '->') !== directed) skip(op.line, op.value);
        const next = operand();
        if (!next) break;
        chain.push(next);
      }
      const a = attrList();
      if (chain.length === 1) {
        if (!kw(t, 'subgraph') && t.type !== '{') {
          applyNode(node(first[0]!, nd, group?.id), a);
        }
        continue;
      }
      for (const ids of chain) for (const id of ids) node(id, nd, group?.id);
      const ea = { ...ed, ...a };
      for (let k = 0; k + 1 < chain.length; k++) for (const from of chain[k]!) for (const to of chain[k + 1]!) edge(from, to, ea);
    }
    i++;
  };

  /** A `subgraph [name] { … }` or a bare `{ … }`: the nodes it holds. A
   *  `cluster…` subgraph is a group. */
  const subgraph = (nd: Attrs, ed: Attrs, parent: GraphGroup | undefined): string[] => {
    let name = '';
    if (kw(peek(), 'subgraph')) {
      i++;
      if (peek()?.type === 'id') name = toks[i++]!.value;
    }
    if (peek()?.type !== '{') return [];
    i++;
    let group = parent;
    if (/^cluster/i.test(name)) {
      group = { id: `cluster:${name}`, label: '', classes: [], ...(parent ? { parent: parent.id } : {}) };
      model.groups.push(group);
    }
    const before = new Set(nodes.keys());
    const startNodes = model.nodes.length;
    const mark = i;
    stmtList(nd, ed, group);
    // The nodes the set names: new ones and the ones it mentions again.
    const named = new Set<string>(model.nodes.slice(startNodes).map((n) => n.id));
    for (const id of before) if (mentioned(toks, mark, i, id)) named.add(id);
    return [...named];
  };

  stmtList({}, {}, undefined);
  if (i < toks.length) skip(toks[i]!.line, toks.slice(i, i + 4).map((t) => t.value).join(' '));
  return {
    ok: true,
    diagram: {
      model,
      ...(title ? { title } : {}),
      classDefs: {},
      skipped,
      ...(ignored.length ? { ignoredStyles: ignored } : {}),
    },
  };
}

/** Whether `id` stands as a node id among tokens `from` … `to`. */
function mentioned(toks: readonly DotToken[], from: number, to: number, id: string): boolean {
  for (let k = from; k < to; k++) {
    const t = toks[k]!;
    if (t.type === 'id' && t.value === id && toks[k + 1]?.type !== '=' && toks[k - 1]?.type !== '=') return true;
  }
  return false;
}
