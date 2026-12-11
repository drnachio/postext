// Mermaid class diagrams and entity-relationship diagrams (#1958): boxes
// with compartments, and the relations between them with their UML or
// crow's-foot ends, read into the graph model.
import type { CompartmentRow, EdgeEnd, GraphEdge, GraphModel, GraphNode, SourceClassDefs } from '../model.js';
import { labelText, readClassDef, readStyleList, unquote, type SourceLine } from './common.js';
import { readDirection } from './flowchart.js';

type Skipped = Array<{ line: number; text: string }>;

/** UML relation ends by their token. */
const CLASS_ENDS: Record<string, EdgeEnd> = {
  '<|': 'triangle', '|>': 'triangle', '*': 'diamond', 'o': 'openDiamond', '<': 'openArrow', '>': 'openArrow', '()': 'circle', '': 'none',
};

const CLASS_REL_RE = /^([\w.~`-]+)\s*(?:"([^"]*)"\s*)?(<\||\*|o|<|\(\))?(--|\.\.)(\|>|\*|o|>|\(\))?\s*(?:"([^"]*)"\s*)?([\w.~`-]+)\s*(?::\s*(.+))?$/;

/** `List~int~` as written in the diagram: `List<int>`. */
const generic = (s: string): string => s.replace(/~([^~]+)~/g, '<$1>').replace(/`/g, '');

function classMember(raw: string): CompartmentRow {
  let text = raw.trim();
  const row: CompartmentRow = { text: '' };
  if (text.endsWith('$')) { row.underline = true; text = text.slice(0, -1); }
  if (text.endsWith('*')) { row.italic = true; text = text.slice(0, -1); }
  row.text = generic(text.trim());
  return row;
}

export function parseClass(lines: SourceLine[]): { model: GraphModel; classDefs: SourceClassDefs; skipped: Skipped } {
  const model: GraphModel = { kind: 'class', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const classDefs: SourceClassDefs = {};
  const skipped: Skipped = [];
  const nodes = new Map<string, GraphNode>();
  let order = 0;
  let open: GraphNode | undefined;
  let namespace: string | undefined;
  const node = (rawId: string): GraphNode => {
    const id = rawId.replace(/~.*$/, '').replace(/`/g, '');
    let n = nodes.get(id);
    if (!n) {
      n = { id, label: generic(rawId.replace(/`/g, '')), shape: 'compartments', classes: [], compartments: [[], []], order: order++, ...(namespace ? { group: namespace } : {}) };
      nodes.set(id, n);
      model.nodes.push(n);
    }
    return n;
  };
  const addMember = (n: GraphNode, raw: string) => {
    const row = classMember(raw);
    if (row.text === '') return;
    // A method has parentheses; anything else is an attribute.
    (/\(.*\)/.test(row.text) ? n.compartments![1]! : n.compartments![0]!).push(row);
  };
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if (open) {
      if (text === '}') { open = undefined; continue; }
      const ann = /^<<(.+)>>$/.exec(text);
      if (ann) { open.annotation = ann[1]!.trim(); continue; }
      addMember(open, text);
      continue;
    }
    if ((m = /^direction\s+(\w+)$/.exec(text))) { model.direction = readDirection(m[1]) ?? model.direction; continue; }
    if (readClassDef(text, classDefs)) continue;
    if ((m = /^namespace\s+([\w.-]+)\s*\{$/.exec(text))) {
      namespace = m[1]!;
      model.groups.push({ id: namespace, label: namespace, classes: [] });
      continue;
    }
    if (text === '}' && namespace) { namespace = undefined; continue; }
    if ((m = /^class\s+([\w~`.-]+)(?:\s*\["([^"]*)"\])?\s*(?::::([\w-]+))?\s*(\{)?\s*(\})?$/.exec(text))) {
      const n = node(m[1]!);
      if (m[2] !== undefined) n.label = labelText(m[2]);
      if (m[3]) n.classes.push(m[3]);
      if (m[4] && !m[5]) open = n;
      continue;
    }
    if ((m = /^cssClass\s+"([^"]+)"\s+([\w-]+)$/.exec(text)) || (m = /^class\s+([\w,\s]+?)\s+([\w-]+)$/.exec(text))) {
      for (const id of m[1]!.split(',')) node(id.trim()).classes.push(m[2]!);
      continue;
    }
    if ((m = /^style\s+(\S+)\s+(.+)$/.exec(text))) {
      const n = node(m[1]!);
      n.style = { ...(n.style ?? {}), ...readStyleList(m[2]!) };
      continue;
    }
    if ((m = /^<<(.+)>>\s+([\w-]+)$/.exec(text))) { node(m[2]!).annotation = m[1]!.trim(); continue; }
    if ((m = /^note\s+for\s+([\w-]+)\s+"(.*)"$/.exec(text))) {
      node(m[1]!);
      model.notes.push({ target: m[1]!, side: 'right', text: labelText(m[2]!) });
      continue;
    }
    if (/^note\s+"/.test(text) || /^(link|click|callback)\b/.test(text)) continue;
    if ((m = CLASS_REL_RE.exec(text))) {
      const a = node(m[1]!);
      const b = node(m[7]!);
      const e: GraphEdge = {
        from: a.id, to: b.id,
        line: m[4] === '..' ? 'dotted' : 'solid',
        start: CLASS_ENDS[m[3] ?? ''] ?? 'none',
        end: CLASS_ENDS[m[5] ?? ''] ?? 'none',
        minLen: 1, classes: [], order: model.edges.length,
      };
      if (m[2]) e.startLabel = m[2];
      if (m[6]) e.endLabel = m[6];
      if (m[8]) e.label = labelText(m[8]);
      model.edges.push(e);
      continue;
    }
    if ((m = /^([\w~`.-]+)\s*:\s*(.+)$/.exec(text))) {
      const n = node(m[1]!);
      const member = m[2]!.trim();
      const ann = /^<<(.+)>>$/.exec(member);
      if (ann) n.annotation = ann[1]!.trim();
      else addMember(n, member);
      continue;
    }
    skipped.push({ line, text });
  }
  return { model, classDefs, skipped };
}

/** Crow's-foot ends by their two characters, read from the entity's side. */
const ER_LEFT: Record<string, EdgeEnd> = { '|o': 'zeroOne', '||': 'one', '}o': 'zeroMany', '}|': 'oneMany' };
const ER_RIGHT: Record<string, EdgeEnd> = { 'o|': 'zeroOne', '||': 'one', 'o{': 'zeroMany', '|{': 'oneMany' };
const ER_REL_RE = /^([\w"-][\w\s"-]*?)\s*(\|o|\|\||\}o|\}\|)(--|\.\.)(o\||\|\||o\{|\|\{)\s*([\w"-][\w\s"-]*?)\s*:\s*(.+)$/;

/** ER aliases written in words (`one or more`, `zero or one` …). */
const ER_WORDS: Array<[RegExp, string]> = [
  [/\bonly one\b|\bexactly one\b/g, '||'],
];

export function parseEr(lines: SourceLine[]): { model: GraphModel; classDefs: SourceClassDefs; skipped: Skipped } {
  const model: GraphModel = { kind: 'er', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const classDefs: SourceClassDefs = {};
  const skipped: Skipped = [];
  const nodes = new Map<string, GraphNode>();
  let order = 0;
  let open: GraphNode | undefined;
  const entity = (raw: string): GraphNode => {
    let name = unquote(raw.trim());
    let label = name;
    const alias = /^([\w-]+)\s*\[\s*"?([^"\]]*)"?\s*\]$/.exec(name);
    if (alias) { name = alias[1]!; label = alias[2]!; }
    let n = nodes.get(name);
    if (!n) {
      n = { id: name, label, shape: 'compartments', classes: [], compartments: [[]], order: order++ };
      nodes.set(name, n);
      model.nodes.push(n);
    } else if (alias) n.label = label;
    return n;
  };
  for (const { line, text: raw } of lines) {
    let text = raw;
    for (const [re, to] of ER_WORDS) text = text.replace(re, to);
    let m: RegExpExecArray | null;
    if (open) {
      if (text === '}') { open = undefined; continue; }
      const attr = /^([\w()[\],.-]+)\s+([\w*-]+)\s*((?:PK|FK|UK)(?:\s*,\s*(?:PK|FK|UK))*)?\s*("([^"]*)")?$/.exec(text);
      if (attr) {
        const cells = [attr[1]!, attr[2]!, (attr[3] ?? '').replace(/\s+/g, ''), attr[5] ?? ''];
        open.compartments![0]!.push({ text: cells.filter(Boolean).join(' '), cells });
      } else open.compartments![0]!.push({ text, cells: [text, '', '', ''] });
      continue;
    }
    if ((m = /^direction\s+(\w+)$/.exec(text))) { model.direction = readDirection(m[1]) ?? model.direction; continue; }
    if (readClassDef(text, classDefs)) continue;
    if ((m = /^(.+?)\s*\{$/.exec(text))) { open = entity(m[1]!); continue; }
    if ((m = ER_REL_RE.exec(text))) {
      const a = entity(m[1]!);
      const b = entity(m[5]!);
      model.edges.push({
        from: a.id, to: b.id, line: m[3] === '..' ? 'dotted' : 'solid',
        start: ER_LEFT[m[2]!] ?? 'none', end: ER_RIGHT[m[4]!] ?? 'none', minLen: 1,
        label: labelText(m[6]!), classes: [], order: model.edges.length,
      });
      continue;
    }
    if ((m = /^class\s+([\w,\s]+?)\s+([\w-]+)$/.exec(text))) {
      for (const id of m[1]!.split(',')) entity(id).classes.push(m[2]!);
      continue;
    }
    if ((m = /^style\s+(\S+)\s+(.+)$/.exec(text))) {
      const n = entity(m[1]!);
      n.style = { ...(n.style ?? {}), ...readStyleList(m[2]!) };
      continue;
    }
    if ((m = /^([\w"-]+)$/.exec(text))) { entity(m[1]!); continue; }
    skipped.push({ line, text });
  }
  return { model, classDefs, skipped };
}
