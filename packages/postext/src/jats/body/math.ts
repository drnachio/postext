// Formulas (#1964): `inline-formula` and `disp-formula` holding MathML 3
// (prefixed `mml:`) and TeX side by side in `<alternatives>`, as PMC and
// JATS4R ask; MathML from the engine's own converter (#1959), TeX as
// written, its `\label`s taken out (the label is the formula's `label`)
// and its `\eqref`s written as the numbers they name.

import { mathMLOf } from '../../math/mathml.js';
import { texLabelMatches } from '../../parse/equationLabels.js';
import { resolveMathRefs } from '../../pipeline/text/statementNumbering.js';
import type { JatsContext } from '../context.js';
import { el, esc } from '../xml.js';

const MATHML_NS = ' xmlns="http://www.w3.org/1998/Math/MathML"';

/** The formula's TeX without its `\label{…}`s and with its references
 *  resolved. */
export function cleanTex(ctx: JatsContext, tex: string): string {
  let out = tex;
  for (const m of texLabelMatches(tex).reverse()) out = out.slice(0, m.start) + out.slice(m.end);
  out = resolveMathRefs(out, (id) => ctx.targets.get(id));
  return out.trim();
}

/** MathML from the engine, every element in the `mml:` prefix. */
function prefixedMathML(ctx: JatsContext, tex: string, display: boolean, id: string): string | undefined {
  const r = mathMLOf(tex, display);
  if (!r) return undefined;
  if (r.error) {
    ctx.warn('mathTexOnly', `A formula MathJax cannot read is kept as TeX only: ${r.error}`, tex);
    return undefined;
  }
  const xml = r.mathml.replace(MATHML_NS, '').replace(/<(\/?)([A-Za-z][\w.-]*)/g, '<$1mml:$2');
  return xml.replace(/^<mml:math/, `<mml:math id="${id}"`);
}

/** A whole LaTeX document around the formula, as PMC's tagging
 *  guidelines show `tex-math`. */
function pmcTex(tex: string, display: boolean): string {
  const env = /^\\begin\{/.test(tex);
  const body = env ? tex : display ? `\\[${tex}\\]` : `$${tex}$`;
  return `\\documentclass[12pt]{minimal}\n\\usepackage{amsmath}\n\\usepackage{amssymb}\n\\usepackage{amsfonts}\n\\begin{document}\n${body}\n\\end{document}`;
}

/** The formula's content: `<alternatives>` of MathML and TeX, or one of
 *  them as the settings ask. */
export function formulaContent(ctx: JatsContext, rawTex: string, display: boolean): string {
  const tex = cleanTex(ctx, rawTex);
  const n = ++ctx.mathCount;
  // The Authoring tag set has no tex-math: MathML only (its annotation
  // keeps the TeX), or the TeX as text where there is no MathML.
  const authoring = ctx.settings.tagSet === 'authoring';
  const mode = authoring ? 'mathml' : ctx.settings.math;
  const texXml = el('tex-math', { id: ctx.ids.fresh(`tex${n}`) }, esc(ctx.settings.profile === 'pmc' ? pmcTex(tex, display) : tex));
  if (mode === 'tex') return texXml;
  const mml = prefixedMathML(ctx, tex, display, ctx.ids.fresh(`mml${n}`));
  if (!mml) {
    if (!ctx.warnings.some((w) => w.code === 'mathTexOnly')) ctx.warn('mathTexOnly', 'Formulas are written as TeX only: start the maths engine (initMathEngine) for MathML');
    return authoring ? esc(tex) : texXml;
  }
  if (mode === 'mathml') return mml;
  return el('alternatives', undefined, mml + texXml);
}

/** `<inline-formula>` */
export function inlineFormula(ctx: JatsContext, tex: string): string {
  return el('inline-formula', undefined, formulaContent(ctx, tex, false));
}

/** `<disp-formula>` with its label: the number the engine prints for its
 *  first `\label`, and an id every label of it points to. */
export function displayFormula(ctx: JatsContext, tex: string): string {
  const labels = texLabelMatches(tex).map((m) => m.label).filter(Boolean);
  const first = labels.find((l) => ctx.targets.has(l));
  const id = first ? ctx.formulas.get(first) : undefined;
  const xmlId = id ?? ctx.ids.fresh(`disp${ctx.mathCount + 1}`);
  const label = first ? ctx.targets.get(first)!.label : undefined;
  return el('disp-formula', { id: xmlId }, (label ? el('label', undefined, esc(label)) : '') + formulaContent(ctx, tex, true));
}
