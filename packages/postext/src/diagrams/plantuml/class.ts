// PlantUML class diagrams (#1969): classes, abstract classes, interfaces,
// enums and the like with their fields and methods (`{static}`,
// `{abstract}`), stereotypes, `extends` / `implements`, relations with
// their ends, multiplicities and labels, packages and notes, read into the
// class model the Mermaid class diagram uses.
import type { CompartmentRow, EdgeEnd, GraphEdge, GraphModel, GraphNode, ParsedDiagram } from '../model.js';
import { labelText, unquote, type SourceLine } from '../mermaid/common.js';

const KINDS = /^(abstract\s+class|abstract|class|interface|enum|annotation|entity|struct|record|exception|metaclass|protocol|circle|diamond)\s+(.+)$/;

const ENDS: Record<string, EdgeEnd> = {
  '<|': 'triangle', '|>': 'triangle', '^': 'triangle', '*': 'diamond', 'o': 'openDiamond', '<': 'openArrow', '>': 'openArrow',
  '#': 'none', 'x': 'cross', '+': 'circle', '}': 'many', '{': 'many', '': 'none',
};

const NAME = String.raw`("[^"]+"|[\w.$:]+)`;
const REL = new RegExp(String.raw`^${NAME}\s*(?:"([^"]*)"\s*)?(<\||\^|\*|o|<|#|x|\+|\})?(-+|\.+)(?:(?:up|down|left|right|u|d|l|r)(?:-+|\.+))?(\|>|\^|\*|o|>|#|x|\+|\{)?\s*(?:"([^"]*)"\s*)?${NAME}\s*(?::\s*(.+))?$`);

/** A member as written, `{static}` underlined and `{abstract}` set
 *  italic. */
function member(raw: string): CompartmentRow {
  let text = raw.trim();
  const row: CompartmentRow = { text: '' };
  if (/\{(static|classifier)\}/.test(text)) { row.underline = true; text = text.replace(/\{(static|classifier)\}\s*/, ''); }
  if (/\{abstract\}/.test(text)) { row.italic = true; text = text.replace(/\{abstract\}\s*/, ''); }
  row.text = text.trim();
  return row;
}

export function parsePlantClass(lines: SourceLine[]): ParsedDiagram {
  const model: GraphModel = { kind: 'class', direction: 'TB', nodes: [], edges: [], groups: [], notes: [] };
  const skipped: Array<{ line: number; text: string }> = [];
  const nodes = new Map<string, GraphNode>();
  const packages: string[] = [];
  let title: string | undefined;
  let open: { node: GraphNode; kind: string } | undefined;
  let note: { target: string; side: 'left' | 'right' | 'top' | 'bottom'; lines: string[] } | undefined;
  const node = (raw: string, label?: string): GraphNode => {
    const id = unquote(raw);
    let n = nodes.get(id);
    if (!n) {
      const group = packages[packages.length - 1];
      n = { id, label: label ?? id, shape: 'compartments', classes: [], compartments: [[], []], order: model.nodes.length, ...(group ? { group } : {}) };
      nodes.set(id, n);
      model.nodes.push(n);
    } else if (label !== undefined) n.label = label;
    return n;
  };
  const addMember = (n: GraphNode, raw: string, kind: string) => {
    const row = member(raw);
    if (row.text === '') return;
    if (kind === 'enum') { n.compartments![0]!.push(...row.text.split(/\s*,\s*/).filter(Boolean).map((t) => ({ text: t }))); return; }
    (/\(.*\)/.test(row.text) ? n.compartments![1]! : n.compartments![0]!).push(row);
  };
  for (const { line, text } of lines) {
    let m: RegExpExecArray | null;
    if (note) {
      if (/^end\s*note$/i.test(text)) { model.notes.push({ target: note.target, side: note.side, text: labelText(note.lines.join('\n')) }); note = undefined; }
      else note.lines.push(text);
      continue;
    }
    if (open) {
      if (text === '}') { open = undefined; continue; }
      // Compartment separators (`--`, `..`, `==`, `__`) are drawn as the
      // fields / methods split.
      if (/^(--|\.\.|==|__)(.*?)(\1)?$/.test(text)) continue;
      addMember(open.node, text, open.kind);
      continue;
    }
    if ((m = /^title\s+(.+)$/.exec(text))) { title = labelText(m[1]!); continue; }
    if (/^left to right direction$/.test(text)) { model.direction = 'LR'; continue; }
    if (/^top to bottom direction$/.test(text)) { model.direction = 'TB'; continue; }
    if (/^(hide|show|set|remove|restore)\b/.test(text)) continue;
    if ((m = /^(package|namespace|folder|frame|rectangle)\s+("[^"]+"|[\w.:-]+)(?:\s+as\s+\w+)?(?:\s+<<[^>]*>>)?\s*(?:#\S+)?\s*\{$/.exec(text))) {
      const id = unquote(m[2]!);
      model.groups.push({ id, label: id, classes: [], ...(packages.length ? { parent: packages[packages.length - 1]! } : {}) });
      packages.push(id);
      continue;
    }
    if (text === '}' && packages.length) { packages.pop(); continue; }
    if ((m = KINDS.exec(text))) {
      const kind = m[1]!.replace(/\s+/g, ' ');
      let rest = m[2]!.trim();
      const body = rest.endsWith('{');
      if (body) rest = rest.slice(0, -1).trim();
      // A body on the same line: `enum Format { PAPER, EBOOK }`.
      const inline = /\{([^{}]*)\}$/.exec(rest);
      if (inline) rest = rest.slice(0, inline.index).trim();
      const stereo = /<<\s*([^>]+?)\s*>>/.exec(rest);
      rest = rest.replace(/<<[^>]*>>/, '').replace(/\s+#\S+/g, '').trim();
      const extAt = rest.search(/\s+(extends|implements)\s+/);
      const ext = extAt >= 0 ? [...rest.slice(extAt).matchAll(/(extends|implements)\s+(.+?)(?=\s+(?:extends|implements)\s|$)/g)] : [];
      if (extAt >= 0) rest = rest.slice(0, extAt).trim();
      const as = /^("[^"]+"|\S+?)(?:<([^>]+)>)?(?:\s+as\s+("[^"]+"|\S+))?$/.exec(rest);
      if (!as) { skipped.push({ line, text }); continue; }
      const [, first, generic, alias] = as;
      const id = alias ? unquote(alias) : unquote(first!);
      const label = `${unquote(first!)}${generic ? `<${generic}>` : ''}`;
      const n = node(id, label);
      const annotation = kind === 'interface' ? 'interface' : kind === 'enum' ? 'enumeration' : kind.startsWith('abstract') ? 'abstract' : kind === 'annotation' ? 'annotation' : undefined;
      if (stereo) n.annotation = stereo[1]!;
      else if (annotation) n.annotation = annotation;
      for (const [, how, list] of ext) {
        for (const parent of list!.split(/\s*,\s*/)) {
          const p = node(parent.trim());
          model.edges.push({ from: p.id, to: n.id, line: how === 'implements' ? 'dotted' : 'solid', start: 'triangle', end: 'none', minLen: 1, classes: [], order: model.edges.length });
        }
      }
      if (inline) for (const part of inline[1]!.split(/[;,]/)) addMember(n, part, kind);
      if (body) open = { node: n, kind };
      continue;
    }
    if ((m = /^note\s+(left|right|top|bottom)\s+of\s+("[^"]+"|[\w.]+)\s*(?::\s*(.*))?$/.exec(text))) {
      const target = node(m[2]!).id;
      const side = m[1] as 'left' | 'right' | 'top' | 'bottom';
      if (m[3] !== undefined) model.notes.push({ target, side, text: labelText(m[3].replace(/\\n/g, '\n')) });
      else note = { target, side, lines: [] };
      continue;
    }
    if ((m = REL.exec(text))) {
      const [, a, startLabel, startTok, body, endTok, endLabel, b, label] = m;
      const e: GraphEdge = {
        from: node(a!).id, to: node(b!).id,
        line: body!.startsWith('.') ? 'dotted' : 'solid',
        start: ENDS[startTok ?? ''] ?? 'none',
        end: ENDS[endTok ?? ''] ?? 'none',
        minLen: 1, classes: [], order: model.edges.length,
        ...(startLabel ? { startLabel } : {}),
        ...(endLabel ? { endLabel } : {}),
      };
      // A label's `>` / `<` reading mark is dropped.
      if (label) e.label = labelText(label.replace(/\s*[<>]\s*$/, '').replace(/^\s*[<>]\s*/, ''));
      model.edges.push(e);
      continue;
    }
    if ((m = /^("[^"]+"|[\w.]+)\s*:\s*(.+)$/.exec(text))) {
      addMember(node(m[1]!), m[2]!, 'class');
      continue;
    }
    skipped.push({ line, text });
  }
  return { model, ...(title ? { title } : {}), classDefs: {}, skipped };
}
