// Mermaid state diagrams (#1958): `stateDiagram` / `stateDiagram-v2`,
// read into the graph model: states as rounded boxes, `[*]` as the start
// dot and the end bullseye of their composite, composite states as groups,
// choice / fork / join, descriptions and notes.
import type { GraphEdge, GraphGroup, GraphModel, GraphNode, SourceClassDefs } from '../model.js';
import { labelText, readClassDef, readStyleList, type SourceLine } from './common.js';
import { memberOf, readDirection } from './flowchart.js';

export function parseState(lines: SourceLine[]): { model: GraphModel; classDefs: SourceClassDefs; skipped: Array<{ line: number; text: string }> } {
  const model: GraphModel = { kind: 'state', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const classDefs: SourceClassDefs = {};
  const skipped: Array<{ line: number; text: string }> = [];
  const nodes = new Map<string, GraphNode>();
  const stack: GraphGroup[] = [];
  let order = 0;
  const scope = () => stack[stack.length - 1];

  const state = (rawId: string, end: 'from' | 'to'): GraphNode => {
    let id = rawId.trim();
    const classes: string[] = [];
    const cls = /:::([\w-]+)$/.exec(id);
    if (cls) { classes.push(cls[1]!); id = id.slice(0, cls.index).trim(); }
    if (id === '[*]') {
      // Each composite has its own start and end; a `[*]` a transition
      // leaves is the start, one it enters the end.
      const g = scope();
      const key = `${g?.id ?? ''}__${end === 'from' ? 'start' : 'end'}`;
      let n = nodes.get(key);
      if (!n) {
        n = { id: key, label: '', shape: end === 'from' ? 'start' : 'end', classes: [], order: order++, ...(g ? { group: g.id } : {}) };
        nodes.set(key, n);
        model.nodes.push(n);
      }
      return n;
    }
    let n = nodes.get(id);
    if (!n) {
      const g = scope();
      n = { id, label: id, shape: 'round', classes: [], order: order++, ...(g ? { group: g.id } : {}) };
      nodes.set(id, n);
      model.nodes.push(n);
    }
    for (const c of classes) if (!n.classes.includes(c)) n.classes.push(c);
    return n;
  };

  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if ((m = /^direction\s+(\w+)$/.exec(text))) {
      const d = readDirection(m[1]);
      if (d && scope()) scope()!.direction = d;
      else if (d) model.direction = d;
      continue;
    }
    if (readClassDef(text, classDefs)) continue;
    if ((m = /^class\s+([^\s]+)\s+([\w-]+)$/.exec(text))) {
      for (const id of m[1]!.split(',')) state(id, 'to').classes.push(m[2]!);
      continue;
    }
    if ((m = /^style\s+(\S+)\s+(.+)$/.exec(text))) {
      const n = state(m[1]!, 'to');
      n.style = { ...(n.style ?? {}), ...readStyleList(m[2]!) };
      continue;
    }
    if ((m = /^state\s+"([^"]*)"\s+as\s+([\w-]+)\s*(\{)?$/.exec(text)) || (m = /^state\s+([\w-]+)\s+as\s+"([^"]*)"\s*(\{)?$/.exec(text))) {
      const quotedFirst = text.startsWith('state "');
      const id = quotedFirst ? m[2]! : m[1]!;
      const label = labelText(quotedFirst ? m[1]! : m[2]!);
      if (m[3]) {
        const g: GraphGroup = { id, label, classes: [], ...(scope() ? { parent: scope()!.id } : {}) };
        model.groups.push(g);
        stack.push(g);
      } else state(id, 'to').label = label;
      continue;
    }
    if ((m = /^state\s+([\w-]+)\s*(<<(choice|fork|join)>>)?\s*(\{)?$/.exec(text))) {
      if (m[4]) {
        const g: GraphGroup = { id: m[1]!, label: m[1]!, classes: [], ...(scope() ? { parent: scope()!.id } : {}) };
        model.groups.push(g);
        stack.push(g);
      } else {
        const n = state(m[1]!, 'to');
        if (m[3] === 'choice') { n.shape = 'diamond'; n.label = ''; }
        else if (m[3]) { n.shape = 'bar'; n.label = ''; }
      }
      continue;
    }
    if (text === '}') { stack.pop(); continue; }
    if (text === '--') continue;
    if ((m = /^note\s+(left|right)\s+of\s+([\w-]+)\s*:\s*(.*)$/i.exec(text))) {
      state(m[2]!, 'to');
      model.notes.push({ target: m[2]!, side: m[1]!.toLowerCase() as 'left' | 'right', text: labelText(m[3]!) });
      continue;
    }
    if ((m = /^note\s+(left|right)\s+of\s+([\w-]+)\s*$/i.exec(text))) {
      // A note over several lines, up to `end note`.
      state(m[2]!, 'to');
      model.notes.push({ target: m[2]!, side: m[1]!.toLowerCase() as 'left' | 'right', text: '' });
      continue;
    }
    if (/^end\s+note$/i.test(text)) continue;
    if ((m = /^(.+?)\s*-->\s*(.+?)(?:\s*:\s*(.*))?$/.exec(text))) {
      const a = state(m[1]!, 'from');
      const b = state(m[2]!, 'to');
      const e: GraphEdge = { from: a.id, to: b.id, line: 'solid', start: 'none', end: 'arrow', minLen: 1, classes: [], order: model.edges.length };
      if (m[3]) e.label = labelText(m[3]);
      model.edges.push(e);
      continue;
    }
    if ((m = /^([\w-]+)\s*:\s*(.+)$/.exec(text))) {
      const n = state(m[1]!, 'to');
      // A description: the state's name over it.
      n.label = n.label === n.id ? `${n.id}\n${labelText(m[2]!)}` : `${n.label}\n${labelText(m[2]!)}`;
      continue;
    }
    if ((m = /^([\w-]+)$/.exec(text))) { state(m[1]!, 'to'); continue; }
    const lastNote = model.notes[model.notes.length - 1];
    if (lastNote && lastNote.text === '') { lastNote.text = labelText(text); continue; }
    skipped.push({ line, text });
  }
  // A transition to or from a composite state goes into it: to its first
  // state, from its last, the node standing for it outside dropped.
  for (const g of model.groups) {
    const n = model.nodes.find((x) => x.id === g.id && x.group !== g.id);
    if (!n) continue;
    const inside = model.nodes.filter((x) => x !== n && memberOf(model.groups, x.group, g.id));
    const own = inside.filter((x) => x.shape !== 'start' && x.shape !== 'end');
    const first = own[0] ?? inside[0];
    const last = own[own.length - 1] ?? inside[inside.length - 1];
    if (!first || !last) continue;
    for (const e of model.edges) {
      if (e.to === n.id) e.to = first.id;
      if (e.from === n.id) e.from = last.id;
    }
    if (n.label !== n.id && g.label === g.id) g.label = n.label;
    model.nodes.splice(model.nodes.indexOf(n), 1);
  }
  return { model, classDefs, skipped };
}
