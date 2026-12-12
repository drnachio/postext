// TeX → presentation MathML (#1959): MathJax's internal MathML tree, the one
// the SVG output and the Word writer read, written out as MathML Core where
// it can be. The result keeps the TeX as `alttext` and as an
// `application/x-tex` annotation, so a reader that cannot render MathML (or
// a tool that wants the source back) still has it.
//
// Nodes are told apart by `kind`, never by class: the engine's MathJax lives
// in one pre-bundled module (./mathjax.ts) and is not imported here.
import type { MmlNode } from '../word/ommlWrite/mml.js';
import { mathJaxConverter } from './engine.js';

const MATHML_NS = 'http://www.w3.org/1998/Math/MathML';
/** MathJax's state after the MathML tree is built, before any output. */
const STATE_COMPILED = 20;

/** Elements MathML Core does not have: browsers draw their content, without
 *  what the element adds (a box, a strike, an action). */
const NOT_CORE = new Set(['menclose', 'maction', 'mfenced', 'mglyph', 'mlabeledtr']);

/** One formula as MathML. */
export interface MathMLResult {
  /** A whole `<math>` element, in the MathML namespace. */
  mathml: string;
  /** Elements written that MathML Core lacks (`menclose` for `\boxed` …):
   *  a reader still shows their content. */
  unsupported: string[];
  /** Macros MathJax did not know (`\foo`), written as red text. */
  unknownMacros: string[];
  /** Equation labels MathJax set (`\tag`), left out of the `<math>`:
   *  MathML Core has no labelled rows. */
  labels: string[];
  /** MathJax's message when the TeX does not parse. */
  error?: string;
}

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

/** Presentation MathML for `tex`, or null before the maths engine has
 *  started ({@link initMathEngine}). `display` writes `display="block"`. */
export function texToMathML(tex: string, display: boolean): MathMLResult | null {
  const converter = mathJaxConverter();
  if (!converter) return null;
  const doc = converter.document as unknown as { convert(tex: string, options: Record<string, unknown>): unknown };
  let root: MmlNode;
  try {
    root = doc.convert(tex, { display, end: STATE_COMPILED }) as MmlNode;
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err);
    return { mathml: emptyMath(tex, display), unsupported: [], unknownMacros: [], labels: [], error };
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

function emptyMath(tex: string, display: boolean): string {
  return `<math xmlns="${MATHML_NS}"${display ? ' display="block"' : ''} alttext="${esc(tex)}"><merror><mtext>${esc(tex)}</mtext></merror></math>`;
}

const cache = new Map<string, MathMLResult>();
const MAX_CACHE = 4096;

/** {@link texToMathML}, cached by formula. */
export function mathMLOf(tex: string, display: boolean): MathMLResult | null {
  const key = `${display ? 'D' : 'I'}|${tex}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const r = texToMathML(tex, display);
  if (!r) return null;
  cache.set(key, r);
  if (cache.size > MAX_CACHE) cache.delete(cache.keys().next().value!);
  return r;
}

/** Forget every cached MathML string. */
export function clearMathMLCache(): void {
  cache.clear();
}
