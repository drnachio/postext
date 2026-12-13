// Mermaid flowcharts (#1958): `flowchart TD` / `graph LR` and their nodes,
// shapes, chained edges, `&` fans, subgraphs, classes, styles and clicks,
// read into the graph model.
import type { EdgeEnd, EdgeLine, GraphDirection, GraphEdge, GraphGroup, GraphModel, GraphNode, NodeShape, SourceClassDefs, SourceStyle } from '../model.js';
import { labelText, readClassDef, readStyleList, safeDiagramLink, splitStatements, unquote, type SourceLine } from './common.js';

export function readDirection(s: string | undefined): GraphDirection | undefined {
  const d = (s ?? '').trim().toUpperCase();
  if (d === 'TB' || d === 'TD') return 'TB';
  if (d === 'BT' || d === 'LR' || d === 'RL') return d;
  return undefined;
}

/** Shape openers, the longest first: [opener, closers, shape]. */
const SHAPES: Array<[string, string[], NodeShape]> = [
  ['(((', [')))'], 'doubleCircle'],
  ['((', ['))'], 'circle'],
  ['([', ['])'], 'stadium'],
  ['[[', [']]'], 'subroutine'],
  ['[(', [')]'], 'cylinder'],
  ['{{', ['}}'], 'hexagon'],
  ['[/', ['/]', '\\]'], 'parallelogram'],
  ['[\\', ['\\]', '/]'], 'parallelogramAlt'],
  ['(', [')'], 'round'],
  ['[', [']'], 'rect'],
  ['{', ['}'], 'diamond'],
  ['>', [']'], 'asymmetric'],
];

/** Shape names of the `A@{ shape: … }` syntax. */
const NAMED_SHAPES: Record<string, NodeShape> = {
  rect: 'rect', proc: 'rect', process: 'rect', rectangle: 'rect',
  rounded: 'round', event: 'round',
  stadium: 'stadium', pill: 'stadium', terminal: 'stadium',
  subproc: 'subroutine', subprocess: 'subroutine', 'fr-rect': 'subroutine', subroutine: 'subroutine',
  cyl: 'cylinder', cylinder: 'cylinder', database: 'cylinder', db: 'cylinder',
  circle: 'circle', circ: 'circle', 'sm-circ': 'start', start: 'start', 'f-circ': 'start',
  'dbl-circ': 'doubleCircle', 'double-circle': 'doubleCircle', 'fr-circ': 'end', stop: 'end',
  diam: 'diamond', diamond: 'diamond', decision: 'diamond', question: 'diamond',
  hex: 'hexagon', hexagon: 'hexagon', prepare: 'hexagon',
  'lean-r': 'parallelogram', 'lean-right': 'parallelogram', 'in-out': 'parallelogram',
  'lean-l': 'parallelogramAlt', 'lean-left': 'parallelogramAlt', 'out-in': 'parallelogramAlt',
  'trap-b': 'trapezoid', trapezoid: 'trapezoid', priority: 'trapezoid',
  'trap-t': 'trapezoidAlt', 'inv-trapezoid': 'trapezoidAlt', manual: 'trapezoidAlt',
  doc: 'document', document: 'document',
  'notch-rect': 'note', card: 'note', notched: 'note',
  'odd': 'asymmetric', flag: 'asymmetric',
  fork: 'bar', join: 'bar',
};

interface NodeRef {
  id: string;
  label?: string;
  shape?: NodeShape;
  classes: string[];
  icon?: string;
}

const ID_RE = /^[^\s\-=.~&;:<>[\](){}|"'`,@]+(?:[-.](?![-.=>ox]|$)[^\s\-=.~&;:<>[\](){}|"'`,@]+)*/u;

/** Find the end of a label from `at`, up to one of `closers`, outside
 *  quotes, counting nested brackets of the closer's own kind. */
function findCloser(s: string, at: number, closers: string[]): { end: number; closer: string } | undefined {
  let quote = '';
  let depth = 0;
  const last = closers[0]![closers[0]!.length - 1]!;
  const open = last === ')' ? '(' : last === ']' ? '[' : last === '}' ? '{' : '';
  for (let i = at; i < s.length; i++) {
    const c = s[i]!;
    if (quote) {
      if (c === quote) quote = '';
      continue;
    }
    if (c === '"' || c === '`') { quote = c; continue; }
    if (depth === 0) {
      for (const cl of closers) if (s.startsWith(cl, i)) return { end: i, closer: cl };
    }
    if (open && c === open) depth++;
    else if (open && c === last && depth > 0) depth--;
  }
  return undefined;
}

/** Read `@{ shape: …, label: "…", icon: "…" }`. */
function readNodeData(body: string): { shape?: NodeShape; label?: string; icon?: string } {
  const out: { shape?: NodeShape; label?: string; icon?: string } = {};
  const re = /([\w-]+)\s*:\s*("(?:[^"\\]|\\.)*"|[^,}]+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(body))) {
    const key = m[1]!.toLowerCase();
    const value = unquote(m[2]!.trim());
    if (key === 'shape') { const s = NAMED_SHAPES[value.toLowerCase()]; if (s) out.shape = s; }
    else if (key === 'label') out.label = value;
    else if (key === 'icon') out.icon = value.replace(/^[\w-]+:/, '');
  }
  return out;
}

/** Read one node reference at `at`: id, shape and label, `@{…}`, `:::class`. */
function readNode(s: string, at: number): { node: NodeRef; end: number } | undefined {
  const m = ID_RE.exec(s.slice(at));
  if (!m) return undefined;
  const node: NodeRef = { id: m[0], classes: [] };
  let i = at + m[0].length;
  for (const [opener, closers, shape] of SHAPES) {
    if (!s.startsWith(opener, i)) continue;
    const found = findCloser(s, i + opener.length, closers);
    if (!found) continue;
    node.label = labelText(s.slice(i + opener.length, found.end));
    node.shape = shape;
    if (opener === '[/' && found.closer === '\\]') node.shape = 'trapezoid';
    if (opener === '[\\' && found.closer === '/]') node.shape = 'trapezoidAlt';
    i = found.end + found.closer.length;
    break;
  }
  if (s.startsWith('@{', i)) {
    const close = s.indexOf('}', i);
    if (close > 0) {
      const data = readNodeData(s.slice(i + 2, close));
      if (data.shape) node.shape = data.shape;
      if (data.label !== undefined) node.label = labelText(data.label);
      if (data.icon) node.icon = data.icon;
      i = close + 1;
    }
  }
  while (s.startsWith(':::', i)) {
    const c = /^:::([\w-]+)/.exec(s.slice(i));
    if (!c) break;
    node.classes.push(c[1]!);
    i += c[0].length;
  }
  return { node, end: i };
}

interface EdgeToken {
  line: EdgeLine;
  start: EdgeEnd;
  end: EdgeEnd;
  minLen: number;
  label?: string;
  endAt: number;
}

const headOf = (c: string | undefined): EdgeEnd => (c === '>' ? 'arrow' : c === 'o' ? 'circle' : c === 'x' ? 'cross' : 'none');
const startOf = (c: string | undefined): EdgeEnd => (c === '<' ? 'arrow' : c === 'o' ? 'circle' : c === 'x' ? 'cross' : 'none');

/** Read an edge at `at`: `-->`, `---`, `-.->`, `==>`, `~~~`, their
 *  lengths and ends (`<-->`, `o--o`, `x--x`), with a label written inside
 *  it (`-- yes -->`) or after it (`-->|yes|`). */
function readEdge(s: string, at: number): EdgeToken | undefined {
  const rest = s.slice(at);
  // A label inside the edge: `-- text -->`, `-. text .->`, `== text ==>`.
  const inner = /^([<ox])?(--|==|-\.)(?=\s)/.exec(rest);
  if (inner) {
    const kind = inner[2]!;
    const closeRe = kind === '--' ? /(-{2,})([>ox])?(?=[\s\w"[(]|$)|(-{3,})/ : kind === '==' ? /(={2,})([>ox])?(?=[\s\w"[(]|$)|(={3,})/ : /\.(-+)([>ox])?/;
    const after = rest.slice(inner[0].length);
    const close = closeRe.exec(after);
    if (close && close.index > 0 && after.slice(0, close.index).trim() !== '') {
      const label = labelText(after.slice(0, close.index));
      const len = (close[1] ?? close[3] ?? '').length;
      const head = close[2];
      return {
        line: kind === '==' ? 'thick' : kind === '-.' ? 'dotted' : 'solid',
        start: startOf(inner[1]),
        end: headOf(head),
        minLen: Math.max(1, kind === '-.' ? len : len - (head ? 1 : 2)),
        label,
        endAt: at + inner[0].length + close.index + close[0].length,
      };
    }
  }
  const m = /^([<ox])?(?:(-{2,})|(={2,})|-(\.+)-|(~{3,}))([>ox](?=[\s|]|$)|>)?/.exec(rest);
  if (!m || (m[1] && !m[2] && !m[3] && !m[4])) return undefined;
  const head = m[6];
  let line: EdgeLine = 'solid';
  let n = 1;
  if (m[2]) n = Math.max(1, m[2].length - (head ? 1 : 2));
  else if (m[3]) { line = 'thick'; n = Math.max(1, m[3].length - (head ? 1 : 2)); }
  else if (m[4]) { line = 'dotted'; n = m[4].length; }
  else if (m[5]) { line = 'invisible'; n = Math.max(1, m[5].length - 2); }
  if (m[1] && !head) return undefined;
  const token: EdgeToken = { line, start: startOf(m[1]), end: headOf(head), minLen: n, endAt: at + m[0].length };
  const pipe = /^\s*\|([^|]*)\|/.exec(s.slice(token.endAt));
  if (pipe) {
    token.label = labelText(pipe[1]!);
    token.endAt += pipe[0].length;
  }
  return token;
}

const skipSpace = (s: string, i: number): number => {
  while (i < s.length && /\s/.test(s[i]!)) i++;
  return i;
};

/** Read a fan of nodes `A & B & C` at `at`. */
function readFan(s: string, at: number): { nodes: NodeRef[]; end: number } | undefined {
  const nodes: NodeRef[] = [];
  let i = skipSpace(s, at);
  while (true) {
    const r = readNode(s, i);
    if (!r) return nodes.length ? { nodes, end: i } : undefined;
    nodes.push(r.node);
    i = skipSpace(s, r.end);
    if (s[i] !== '&') return { nodes, end: i };
    i = skipSpace(s, i + 1);
  }
}

export interface FlowchartResult {
  model: GraphModel;
  classDefs: SourceClassDefs;
  skipped: Array<{ line: number; text: string }>;
}

/** Read a flowchart from its lines, the header line first. */
export function parseFlowchart(lines: SourceLine[], headerRest: string): FlowchartResult {
  const model: GraphModel = { kind: 'flowchart', direction: readDirection(headerRest.split(/\s+/)[0]) ?? 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const classDefs: SourceClassDefs = {};
  const skipped: FlowchartResult['skipped'] = [];
  const nodes = new Map<string, GraphNode>();
  const groupStack: GraphGroup[] = [];
  const linkStyles: Array<{ index: number | 'default'; style: SourceStyle }> = [];
  let order = 0;

  const touch = (ref: NodeRef): GraphNode => {
    let n = nodes.get(ref.id);
    if (!n) {
      n = { id: ref.id, label: ref.id, shape: 'rect', classes: [], order: order++ };
      const g = groupStack[groupStack.length - 1];
      if (g) n.group = g.id;
      nodes.set(ref.id, n);
      model.nodes.push(n);
    }
    if (ref.label !== undefined) n.label = ref.label;
    if (ref.shape) n.shape = ref.shape;
    if (ref.icon) n.icon = ref.icon;
    for (const c of ref.classes) if (!n.classes.includes(c)) n.classes.push(c);
    return n;
  };

  const statement = (text: string, line: number): void => {
    let m: RegExpExecArray | null;
    if ((m = /^subgraph\b\s*(.*)$/.exec(text))) {
      const body = m[1]!.trim();
      let id: string;
      let label: string;
      const bracket = /^([^\s[]+)\s*\[(.*)\]\s*$/.exec(body);
      if (bracket) { id = bracket[1]!; label = labelText(bracket[2]!); }
      else if (/^["`]/.test(body)) { label = labelText(body); id = `subgraph-${model.groups.length + 1}`; }
      else if (body === '') { id = `subgraph-${model.groups.length + 1}`; label = ''; }
      else { id = body.split(/\s+/)[0]!; label = labelText(body); }
      const parent = groupStack[groupStack.length - 1];
      const g: GraphGroup = { id, label, classes: [], ...(parent ? { parent: parent.id } : {}) };
      model.groups.push(g);
      groupStack.push(g);
      return;
    }
    if (text === 'end') { groupStack.pop(); return; }
    if ((m = /^direction\s+(\w+)$/.exec(text))) {
      const d = readDirection(m[1]);
      const g = groupStack[groupStack.length - 1];
      if (d && g) g.direction = d;
      else if (d) model.direction = d;
      return;
    }
    if (readClassDef(text, classDefs)) return;
    if ((m = /^class\s+([^\s]+)\s+([\w-]+)$/.exec(text))) {
      for (const id of m[1]!.split(',')) {
        const g = model.groups.find((x) => x.id === id.trim());
        if (g) g.classes.push(m[2]!);
        else touch({ id: id.trim(), classes: [m[2]!] });
      }
      return;
    }
    if ((m = /^style\s+(\S+)\s+(.+)$/.exec(text))) {
      const g = model.groups.find((x) => x.id === m![1]);
      if (g) g.style = { ...(g.style ?? {}), ...readStyleList(m[2]!) };
      else {
        const n = touch({ id: m[1]!, classes: [] });
        n.style = { ...(n.style ?? {}), ...readStyleList(m[2]!) };
      }
      return;
    }
    if ((m = /^linkStyle\s+([\d,\s]+|default)\s+(.+)$/.exec(text))) {
      const style = readStyleList(m[2]!);
      if (m[1] === 'default') linkStyles.push({ index: 'default', style });
      else for (const k of m[1]!.split(',')) linkStyles.push({ index: Number(k.trim()), style });
      return;
    }
    if ((m = /^click\s+(\S+)\s+(.*)$/.exec(text))) {
      const n = touch({ id: m[1]!, classes: [] });
      readClick(n, m[2]!);
      return;
    }
    // A chain: fan (edge fan)*.
    let i = 0;
    const first = readFan(text, i);
    if (!first) { skipped.push({ line, text }); return; }
    let left = first.nodes.map(touch);
    i = skipSpace(text, first.end);
    while (i < text.length) {
      const edge = readEdge(text, i);
      if (!edge) break;
      const next = readFan(text, edge.endAt);
      if (!next) break;
      const right = next.nodes.map(touch);
      for (const a of left) for (const b of right) {
        const e: GraphEdge = { from: a.id, to: b.id, line: edge.line, start: edge.start, end: edge.end, minLen: edge.minLen, classes: [], order: model.edges.length };
        if (edge.label) e.label = edge.label;
        model.edges.push(e);
      }
      left = right;
      i = skipSpace(text, next.end);
    }
    if (i < text.length) skipped.push({ line, text: text.slice(i) });
  };

  for (const { line, text } of lines) for (const st of splitStatements(text)) statement(st, line);

  for (const ls of linkStyles) {
    const targets = ls.index === 'default' ? model.edges : [model.edges[ls.index]].filter((e): e is GraphEdge => !!e);
    for (const e of targets) e.style = { ...(e.style ?? {}), ...ls.style };
  }
  // An edge to a subgraph's id goes to the subgraph: a node standing for it
  // that was never given a shape or a label is dropped, its edges taken by
  // the group's first member.
  for (const g of model.groups) {
    const n = nodes.get(g.id);
    if (!n || n.label !== g.id || n.shape !== 'rect') continue;
    const member = model.nodes.find((x) => x !== n && memberOf(model.groups, x.group, g.id));
    if (!member) continue;
    for (const e of model.edges) {
      if (e.from === g.id) e.from = member.id;
      if (e.to === g.id) e.to = member.id;
    }
    model.nodes.splice(model.nodes.indexOf(n), 1);
    nodes.delete(g.id);
  }
  return { model, classDefs, skipped };
}

/** Whether group `inner` is `outer` or inside it. */
export function memberOf(groups: readonly GraphGroup[], inner: string | undefined, outer: string): boolean {
  let g = inner;
  for (let k = 0; g !== undefined && k < 64; k++) {
    if (g === outer) return true;
    g = groups.find((x) => x.id === g)?.parent;
  }
  return false;
}

/** What a `click` line gives its node (#1971): `click A "url" "tip"`,
 *  `click A href "url" "tip" _blank`; a callback (`click A fn "tip"`,
 *  `click A call fn()`) gives its tooltip alone, as Postext runs no script. */
function readClick(n: GraphNode, args: string): void {
  const rest = args.trim();
  const strings = [...rest.matchAll(/"([^"]*)"/g)].map((x) => x[1]!);
  const target = /\b(_blank|_self|_parent|_top)\s*$/.exec(rest)?.[1];
  if (/^(?:href\s+)?"/.test(rest)) {
    const url = strings[0]?.trim();
    if (url && safeDiagramLink(url)) {
      n.link = url;
      if (target) n.linkTarget = target;
    }
    if (strings[1] !== undefined) n.tooltip = strings[1];
    return;
  }
  // A callback: its tooltip, if it has one.
  if (strings[0] !== undefined) n.tooltip = strings[0];
}
