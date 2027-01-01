// TeX → presentation MathML (#1959): MathJax's internal MathML tree, the one
// the SVG output and the Word writer read, written out as MathML Core where
// it can be. The result keeps the TeX as `alttext` and as an
// `application/x-tex` annotation, so a reader that cannot render MathML (or
// a tool that wants the source back) still has it.
//
// Nodes are told apart by `kind`, never by class: the engine's MathJax lives
// in one pre-bundled module (./mathjax.ts) and is not imported here.
import type { MmlNode } from '../word/ommlWrite/mml.js';
import type { MathJaxConverter } from './mathjax.js';
import type { MathMLResult } from './mathml.js';
import { errorMarkup } from './failure.js';

const MATHML_NS = 'http://www.w3.org/1998/Math/MathML';
/** MathJax's state after the MathML tree is built, before any output. */
const STATE_COMPILED = 20;

/** Elements MathML Core does not have: browsers draw their content, without
 *  what the element adds (a box, a strike, an action). */
const NOT_CORE = new Set(['menclose', 'maction', 'mfenced', 'mglyph', 'mlabeledtr']);

const esc = (s: string): string =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const kidsOf = (n: MmlNode): MmlNode[] => n.childNodes.filter((c): c is MmlNode => c !== null && c !== undefined);

function textOf(n: MmlNode): string {
  if (n.kind === 'text') return n.getText?.() ?? '';
  return kidsOf(n).map(textOf).join('');
}

interface AttrBag {
  getExplicitNames?(): string[];
  getExplicit(name: string): unknown;
}

function attrsOf(n: MmlNode): string {
  const a = n.attributes as unknown as AttrBag | undefined;
  const names = a?.getExplicitNames?.() ?? [];
  let out = '';
  for (const name of names) {
    const v = a!.getExplicit(name);
    if (v === undefined || v === null || name.startsWith('data-mjx')) continue;
    out += ` ${name}="${esc(String(v))}"`;
  }
  return out;
}

interface Walk {
  unsupported: Set<string>;
  unknownMacros: Set<string>;
  labels: string[];
  error?: string;
}

function write(n: MmlNode, w: Walk): string {
  const kind = n.kind;
  if (kind === 'text') return esc(n.getText?.() ?? '');
  // A row MathJax only infers (the body of `math`, `mtd`, `msqrt` …) is
  // written as its children: the parent takes any number of them.
  if (n.isInferred) return kidsOf(n).map((k) => write(k, w)).join('');
  if (kind === 'merror') {
    w.error ??= textOf(n);
    return `<merror>${kidsOf(n).map((k) => write(k, w)).join('')}</merror>`;
  }
  // A TeX atom groups like a row.
  if (kind === 'TeXAtom') return `<mrow>${kidsOf(n).map((k) => write(k, w)).join('')}</mrow>`;
  if (kind === 'mi' && textOf(n) === '') return '';
  if (kind === 'mtext') {
    const t = textOf(n);
    const color = (n.attributes as unknown as AttrBag | undefined)?.getExplicit('mathcolor');
    if (t.startsWith('\\') && color === 'red') w.unknownMacros.add(t);
  }
  // An equation label (`\tag`): its first cell is the label. Core has no
  // labelled rows, so the row is written plain and the label kept apart.
  if (kind === 'mlabeledtr') {
    const [label, ...cells] = kidsOf(n);
    if (label) w.labels.push(textOf(label).trim());
    return `<mtr${attrsOf(n)}>${cells.map((k) => write(k, w)).join('')}</mtr>`;
  }
  if (NOT_CORE.has(kind)) w.unsupported.add(kind);
  const inner = kidsOf(n).map((k) => write(k, w)).join('');
  return `<${kind}${attrsOf(n)}>${inner}</${kind}>`;
}

export function markup(converter: MathJaxConverter, tex: string, display: boolean): MathMLResult {
  const doc = converter.document as unknown as { convert(tex: string, options: Record<string, unknown>): unknown };
  let root: MmlNode;
  try {
    root = doc.convert(tex, { display, end: STATE_COMPILED }) as MmlNode;
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err);
    return errorMarkup(tex, display, error);
  }
  const w: Walk = { unsupported: new Set(), unknownMacros: new Set(), labels: [] };
  const body = kidsOf(root).map((k) => write(k, w)).join('');
  const mathml = `<math xmlns="${MATHML_NS}"${display ? ' display="block"' : ''} alttext="${esc(tex)}"><semantics><mrow>${body}</mrow><annotation encoding="application/x-tex">${esc(tex)}</annotation></semantics></math>`;
  return {
    mathml,
    unsupported: [...w.unsupported],
    unknownMacros: [...w.unknownMacros],
    labels: w.labels,
    ...(w.error ? { error: w.error } : {}),
  };
}
