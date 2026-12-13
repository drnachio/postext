// Mermaid mind maps (#1969): a tree written by indentation, each node with
// its shape (`[box]`, `(round)`, `((circle))`, `))bang((`, `)cloud(`,
// `{{hexagon}}`), `::icon(…)` and `:::class` lines, read into the mind map
// model. The indentation is read from the raw source, since the prelude
// trims each line.
import type { MindmapModel, MindmapNode, MindmapShape } from '../model.js';
import { labelText, type SourceLine } from './common.js';

type Skipped = Array<{ line: number; text: string }>;

/** Shape delimiters, the longest first: [open, close, shape]. */
const SHAPES: Array<[string, string, MindmapShape]> = [
  ['((', '))', 'circle'],
  ['))', '((', 'bang'],
  ['{{', '}}', 'hexagon'],
  [')', '(', 'cloud'],
  ['(', ')', 'round'],
  ['[', ']', 'rect'],
];

function readNode(text: string): { label: string; shape: MindmapShape } {
  for (const [open, close, shape] of SHAPES) {
    const at = text.indexOf(open);
    if (at < 0 || !text.endsWith(close) || text.length < at + open.length + close.length) continue;
    // `id[label]`: the id (before the bracket) gives way to the label.
    const inner = text.slice(at + open.length, text.length - close.length);
    // An id holds no space: `a (b)` is a plain label.
    if (inner.trim() === '' || /\s/.test(text.slice(0, at))) continue;
    return { label: labelText(inner), shape };
  }
  return { label: labelText(text), shape: 'default' };
}

/** `lines` with each line's indentation from `source`. */
export function parseMindmap(lines: SourceLine[], source: string): { model: MindmapModel; skipped: Skipped } {
  const raw = source.replace(/\r\n?/g, '\n').split('\n');
  const model: MindmapModel = { kind: 'mindmap' };
  const skipped: Skipped = [];
  const stack: Array<{ indent: number; node: MindmapNode }> = [];
  for (const { line, text } of lines) {
    const rawLine = raw[line - 1] ?? text;
    const indent = (/^[ \t]*/.exec(rawLine)![0]).replace(/\t/g, '    ').length;
    let m: RegExpExecArray | null;
    const last = stack[stack.length - 1]?.node;
    if ((m = /^::icon\((.*)\)$/.exec(text))) {
      if (last) last.icon = m[1]!.trim();
      continue;
    }
    if ((m = /^:::\s*(.+)$/.exec(text))) {
      if (last) last.classes.push(...m[1]!.split(/\s+/).filter(Boolean));
      continue;
    }
    const { label, shape } = readNode(text);
    const node: MindmapNode = { label, shape, classes: [], children: [] };
    while (stack.length && stack[stack.length - 1]!.indent >= indent) stack.pop();
    const parent = stack[stack.length - 1]?.node;
    if (parent) parent.children.push(node);
    else if (!model.root) model.root = node;
    else {
      // A second root: Mermaid allows one.
      skipped.push({ line, text });
      continue;
    }
    stack.push({ indent, node });
  }
  return { model, skipped };
}
