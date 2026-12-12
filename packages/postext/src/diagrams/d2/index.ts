// D2 (#1969): shapes, connections (`->`, `<-`, `<->`, `--`, chains),
// labels, containers (`a.b`, `a: { … }`), `direction`, the `shape`,
// `label`, `style.*`, `link`, `tooltip` and `class` keys, and `sql_table`
// / `class` shapes as compartment boxes, read into the flowchart model.
// What the subset leaves out (`layers`, `vars`, globs, imports …) is
// reported line by line.
import type { CompartmentRow, EdgeEnd, GraphEdge, GraphGroup, GraphModel, GraphNode, NodeShape, ParsedDiagram, SourceStyle } from '../model.js';
import { readD2, type D2Statement } from './read.js';

export type D2Parse = { ok: true; diagram: ParsedDiagram } | { ok: false; error: 'empty' };

const SHAPES: Record<string, NodeShape> = {
  rectangle: 'rect', square: 'rect', page: 'document', document: 'document', parallelogram: 'parallelogram', cylinder: 'cylinder',
  queue: 'stadium', package: 'subroutine', step: 'asymmetric', callout: 'note', stored_data: 'cylinder', person: 'circle',
  diamond: 'diamond', oval: 'ellipse', circle: 'circle', hexagon: 'hexagon', cloud: 'round', text: 'rect', code: 'rect',
  image: 'rect', c4_person: 'circle', sql_table: 'compartments', class: 'compartments',
};

const ARROWHEADS: Record<string, EdgeEnd> = {
  triangle: 'arrow', arrow: 'openArrow', diamond: 'openDiamond', circle: 'circle', box: 'arrow', cross: 'cross',
  'cf-one': 'one', 'cf-one-required': 'one', 'cf-many': 'many', 'cf-many-required': 'oneMany', none: 'none',
};

/** Keys D2 reads that the drawing takes, or the book's style sets. */
const STYLE_READ = new Set(['fill', 'stroke', 'stroke-width', 'stroke-dash', 'font-color', 'bold']);
const STYLE_LOOK = new Set(['font-size', 'font', 'opacity', 'border-radius', 'shadow', 'italic', 'underline', 'animated', 'double-border', 'multiple', '3d', 'text-transform', 'fill-pattern']);
const QUIET = new Set(['near', 'width', 'height', 'top', 'left', 'tooltip', 'link', 'icon', 'constraint']);
const UNSUPPORTED = new Set(['layers', 'scenarios', 'steps', 'vars', 'classes', 'grid-rows', 'grid-columns', 'grid-gap', 'vertical-gap', 'horizontal-gap', 'label.near', 'icon.near']);

interface Entity {
  path: string;
  label?: string;
  shape?: string;
  style: SourceStyle;
  classes: string[];
  link?: string;
  tooltip?: string;
  icon?: string;
  children: string[];
  rows: CompartmentRow[];
  order: number;
}

export function parseD2(source: string): D2Parse {
  const { statements, skipped } = readD2(source);
  if (statements.length === 0 && skipped.length === 0) return { ok: false, error: 'empty' };
  const model: GraphModel = { kind: 'flowchart', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const entities = new Map<string, Entity>();
  const ignored: string[] = [];
  const ignore = (k: string) => { if (!ignored.includes(k)) ignored.push(k); };
  let order = 0;
  const entity = (path: string): Entity => {
    let e = entities.get(path);
    if (!e) {
      e = { path, style: {}, classes: [], children: [], rows: [], order: order++ };
      entities.set(path, e);
      const dot = path.lastIndexOf('\u0000');
      if (dot > 0) {
        const parent = entity(path.slice(0, dot));
        if (!parent.children.includes(path)) parent.children.push(path);
      }
    }
    return e;
  };
  const tableShape = (e: Entity | undefined) => e?.shape === 'sql_table' || e?.shape === 'class';
  const connections: Array<{ from: string; to: string; op: string; label?: string; style: SourceStyle; start?: EdgeEnd; end?: EdgeEnd; classes: string[] }> = [];

  /** Apply `key: value` (a reserved key) to entity `e`; false when the key
   *  is not reserved. */
  const attribute = (e: Entity, key: string[], value: string | undefined, line: number): boolean => {
    const [k, ...rest] = key;
    if (k === 'shape') { e.shape = (value ?? '').toLowerCase(); if (!SHAPES[e.shape]) skipped.push({ line, text: `shape: ${value}` }); return true; }
    if (k === 'label') { if (value !== undefined) e.label = value; return true; }
    if (k === 'link') { if (value) e.link = value; return true; }
    if (k === 'tooltip') { if (value) e.tooltip = value; return true; }
    if (k === 'icon') { if (value) e.icon = value; return true; }
    if (k === 'class') { if (value) e.classes.push(...value.replace(/^\[|\]$/g, '').split(/[;,\s]+/).filter(Boolean)); return true; }
    if (k === 'style') {
      const sk = rest[0];
      if (!sk) return true;
      styleKey(e.style, sk, value, line);
      return true;
    }
    if (k !== undefined && (QUIET.has(k) || k === 'direction')) return true;
    if (k !== undefined && UNSUPPORTED.has(k)) { skipped.push({ line, text: key.join('.') }); return true; }
    return false;
  };
  const styleKey = (s: SourceStyle, k: string, value: string | undefined, line: number) => {
    if (STYLE_LOOK.has(k)) { ignore(`style.${k}`); return; }
    if (!STYLE_READ.has(k) || value === undefined) { skipped.push({ line, text: `style.${k}` }); return; }
    if (k === 'fill') s.fill = value;
    else if (k === 'stroke') s.stroke = value;
    else if (k === 'stroke-width') s.strokeWidth = Number(value) || 1;
    else if (k === 'stroke-dash') { if (Number(value) > 0) s.dash = true; }
    else if (k === 'font-color') s.color = value;
    else if (k === 'bold' && value === 'true') s.fontWeight = 'bold';
  };

  const walk = (list: readonly D2Statement[], scope: string[]) => {
    for (const st of list) {
      if (st.type === 'connection') {
        const ends = st.chain.map((p) => [...scope, ...p]);
        for (const p of ends) entity(p.join('\u0000'));
        for (let k = 0; k + 1 < ends.length; k++) {
          const op = st.ops[k]!;
          const c = { from: ends[k]!.join('\u0000'), to: ends[k + 1]!.join('\u0000'), op, style: {} as SourceStyle, classes: [] as string[], ...(st.value !== undefined && k === ends.length - 2 ? { label: st.value } : {}) } as (typeof connections)[number];
          for (const b of st.block ?? []) {
            if (b.type !== 'key') { skipped.push({ line: b.line, text: 'connection' }); continue; }
            const [bk, ...br] = b.key;
            if (bk === 'label' && b.value !== undefined) c.label = b.value;
            else if (bk === 'style' && br[0]) styleKey(c.style, br[0], b.value, b.line);
            else if (bk === 'style' && b.block) for (const x of b.block) { if (x.type === 'key') styleKey(c.style, x.key[0]!, x.value, x.line); }
            else if (bk === 'class' && b.value) c.classes.push(b.value);
            else if ((bk === 'source-arrowhead' || bk === 'target-arrowhead')) {
              const shape = br[0] === 'shape' ? b.value : b.block?.find((x) => x.type === 'key' && x.key[0] === 'shape')?.value;
              const end = shape ? ARROWHEADS[shape] : undefined;
              if (shape && !end) skipped.push({ line: b.line, text: `${bk}.shape: ${shape}` });
              if (end) { if (bk === 'source-arrowhead') c.start = end; else c.end = end; }
            } else skipped.push({ line: b.line, text: b.key.join('.') });
          }
          connections.push(c);
        }
        continue;
      }
      const [first] = st.key;
      // `direction` at the top sets the graph's.
      if (first === 'direction' && scope.length === 0 && st.key.length === 1) {
        const d = ({ right: 'LR', left: 'RL', down: 'TB', up: 'BT' } as const)[(st.value ?? '').toLowerCase() as 'right'];
        if (d) model.direction = d;
        continue;
      }
      if (first !== undefined && UNSUPPORTED.has(first)) { skipped.push({ line: st.line, text: st.key.join('.') }); continue; }
      if (scope.length > 0 && attribute(entity(scope.join('\u0000')), st.key, st.value, st.line)) {
        if (st.key[0] === 'style' && st.block) for (const x of st.block) { if (x.type === 'key') styleKey(entity(scope.join('\u0000')).style, x.key[0]!, x.value, x.line); }
        continue;
      }
      // `a.b.shape: circle`: an attribute at the end of a path.
      const reservedAt = st.key.findIndex((k) => k === 'shape' || k === 'label' || k === 'style' || k === 'link' || k === 'tooltip' || k === 'icon' || k === 'class' || QUIET.has(k));
      if (reservedAt > 0) {
        const e = entity([...scope, ...st.key.slice(0, reservedAt)].join('\u0000'));
        attribute(e, st.key.slice(reservedAt), st.value, st.line);
        if (st.key[reservedAt] === 'style' && st.block) for (const x of st.block) { if (x.type === 'key') styleKey(e.style, x.key[0]!, x.value, x.line); }
        continue;
      }
      const path = [...scope, ...st.key];
      const parent = entities.get(scope.join('\u0000'));
      if (scope.length > 0 && tableShape(parent)) {
        // A field of a table or class box: `id: int {constraint: primary_key}`.
        const constraint = st.block?.find((b) => b.type === 'key' && b.key[0] === 'constraint')?.value;
        parent!.rows.push({ text: [st.key.join('.'), st.value].filter(Boolean).join(': ') + (constraint ? `  ${constraintMark(constraint)}` : ''), ...(constraint ? { cells: [st.key.join('.'), st.value ?? '', constraintMark(constraint)] } : {}) });
        continue;
      }
      const e = entity(path.join('\u0000'));
      if (st.value !== undefined && !/^\s*$/.test(st.value)) e.label = st.value;
      if (st.block) walk(st.block, path);
    }
  };
  walk(statements, []);

  // Containers are groups; every other entity is a node.
  const isGroup = (e: Entity) => e.children.length > 0 && !tableShape(e);
  const parentOf = (path: string) => { const k = path.lastIndexOf('\u0000'); return k > 0 ? path.slice(0, k) : undefined; };
  const lastName = (path: string) => path.slice(path.lastIndexOf('\u0000') + 1);
  const sorted = [...entities.values()].sort((a, b) => a.order - b.order);
  for (const e of sorted) {
    const parent = parentOf(e.path);
    const display = (e.path).split('\u0000').join('.');
    if (isGroup(e)) {
      const g: GraphGroup = { id: display, label: e.label ?? lastName(e.path), classes: e.classes, ...(parent ? { parent: parent.split('\u0000').join('.') } : {}), ...(Object.keys(e.style).length ? { style: e.style } : {}) };
      model.groups.push(g);
      continue;
    }
    const shape = SHAPES[e.shape ?? 'rectangle'] ?? 'rect';
    const n: GraphNode = {
      id: display, label: e.label ?? lastName(e.path), shape, classes: e.classes, order: model.nodes.length,
      ...(parent ? { group: parent.split('\u0000').join('.') } : {}),
      ...(Object.keys(e.style).length ? { style: e.style } : {}),
      ...(e.link ? { link: e.link } : {}),
      ...(e.tooltip ? { tooltip: e.tooltip } : {}),
    };
    if (shape === 'compartments') {
      n.compartments = e.shape === 'class'
        ? [e.rows.filter((r) => !/\(/.test(r.text)), e.rows.filter((r) => /\(/.test(r.text))]
        : [e.rows];
      if (e.shape === 'sql_table') n.compartments = [e.rows.map((r) => ({ text: r.text, ...(r.cells ? { cells: r.cells } : { cells: r.text.split(': ') }) }))];
    }
    model.nodes.push(n);
  }
  // A connection to a container meets its first member.
  const firstMember = (id: string): string => {
    const g = model.groups.find((x) => x.id === id);
    if (!g) return id;
    const n = model.nodes.find((x) => x.group !== undefined && (x.group === id || x.group.startsWith(`${id}.`)));
    return n ? n.id : id;
  };
  for (const c of connections) {
    const from = firstMember(c.from.split('\u0000').join('.'));
    const to = firstMember(c.to.split('\u0000').join('.'));
    if (!model.nodes.some((n) => n.id === from) || !model.nodes.some((n) => n.id === to)) continue;
    const reverse = c.op === '<-';
    const both = c.op === '<->';
    const edge: GraphEdge = {
      from, to, line: c.style.dash ? 'dotted' : 'solid',
      start: c.start ?? (reverse || both ? 'arrow' : 'none'),
      end: c.end ?? (c.op === '--' || reverse ? 'none' : 'arrow'),
      minLen: 1, classes: c.classes, order: model.edges.length,
      ...(c.label ? { label: c.label } : {}),
    };
    const s = { ...c.style };
    delete s.dash;
    if (Object.keys(s).length) edge.style = s;
    model.edges.push(edge);
  }
  skipped.sort((a, b) => a.line - b.line);
  return { ok: true, diagram: { model, classDefs: {}, skipped, ...(ignored.length ? { ignoredStyles: ignored } : {}) } };
}

function constraintMark(c: string): string {
  const v = c.replace(/^\[|\]$/g, '').split(/[;,]\s*/).map((x) => x.trim());
  return v.map((x) => (x === 'primary_key' ? 'PK' : x === 'foreign_key' ? 'FK' : x === 'unique' ? 'UNQ' : x)).join(', ');
}
