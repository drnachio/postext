// Editable Office Math. Installed packages use the Rust writer. Hosts
// can also supply a running converter and its own MathML tree. Keep that
// synchronous interface available even before loading an engine.
import { startConverter } from './start.js';
import type { MathJaxConverter } from '../../math/converter.js';
import type { MmlNode } from './mml.js';
import type { RunOptions } from './runs.js';
import { convertNode } from './convert.js';
import { convertRow } from './rows.js';
import { splitTag } from './tags.js';

export { UnsupportedMath } from './mml.js';
export type { MmlNode } from './mml.js';
export type { RunOptions } from './runs.js';

/** MathJax's STATE.COMPILED: convert stops at the MathML tree. */
const STATE_COMPILED = 20;

type Writer = (tex: string, display: boolean, options: RunOptions) => string | null;
let converter: MathJaxConverter | Writer | null = null;
let starting: Promise<void> | null = null;

/** Start the TeX input for editable Word equations. Concurrent callers
 *  share the request. A supplied converter or reset takes precedence. */
export async function initTexToOmml(): Promise<void> {
  if (converter) return;
  if (starting) return starting;
  const pending = startConverter().then((ready) => {
    if (starting === pending) converter = ready;
  }).finally(() => {
    if (starting === pending) starting = null;
  });
  starting = pending;
  return pending;
}

/** Pass an existing converter. A null value clears either kind of writer. */
export function setTexToOmmlConverter(c: MathJaxConverter | null): void {
  starting = null;
  converter = c;
}

/** Whether the converter from TeX to Word's equations has loaded. */
export const isTexToOmmlReady = (): boolean => converter !== null;

/** MathJax's MathML tree for `tex`, or null (no converter, or a TeX error). */
export function texToMml(tex: string, display: boolean): MmlNode | null {
  if (!converter || typeof converter === 'function') return null;
  const doc = converter.document as unknown as {
    convert(tex: string, options: Record<string, unknown>): unknown;
  };
  try {
    return doc.convert(tex, { display, end: STATE_COMPILED }) as MmlNode;
  } catch {
    return null;
  }
}

/** OMML for a MathML tree: the content of one `m:oMath`. Throws
 *  UnsupportedMath for what it cannot express. */
export function mmlToOmmlContent(root: MmlNode, options: RunOptions = {}): string {
  return convertNode(root, options);
}

/**
 * An `m:oMath` (inline) or `m:oMathPara` holding one `m:oMath` (display) for
 * `tex`, with `m:` and `w:` prefixes the host part declares. Null when the
 * converter is not running, the TeX does not parse, or a construct has no
 * OMML form (equation tags, `merror`, unusual `menclose` notations …).
 */
export function texToOmml(tex: string, display: boolean, options: RunOptions = {}): string | null {
  if (typeof converter === 'function') return converter(tex, display, options);
  const root = texToMml(tex, display);
  if (!root) return null;
  let content: string;
  try {
    content = mmlToOmmlContent(root, { ...options, display });
  } catch {
    // UnsupportedMath, or a tree shape the writer does not expect: the
    // caller's picture fallback is safer than a broken equation.
    return null;
  }
  const oMath = `<m:oMath>${content}</m:oMath>`;
  return display ? `<m:oMathPara>${oMath}</m:oMathPara>` : oMath;
}

export interface DisplayOmml {
  /** `m:oMathPara` for an equation without a number; a bare `m:oMath`
   *  for a numbered one, which shares its paragraph with the number. */
  omml: string;
  /** The equation number (`(1)` for `\tag{1}`), set beside the equation. */
  tag?: string;
}

/** A display equation for `tex`, its `\tag` split off as a number for the
 *  caller to set at the right of the line. Null as for texToOmml. */
export function texToDisplayOmml(tex: string, options: RunOptions = {}): DisplayOmml | null {
  const root = texToMml(tex, true);
  if (!root) return null;
  const tagged = splitTag(root);
  if (!tagged) {
    const omml = texToOmml(tex, true, options);
    return omml === null ? null : { omml };
  }
  try {
    return { omml: `<m:oMath>${convertRow(tagged.body, { ...options, display: true })}</m:oMath>`, tag: tagged.tag };
  } catch {
    return null;
  }
}
