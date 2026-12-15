// The warnings of accessible maths (#1959): formulas whose MathML a screen
// reader or an EPUB reading system will not get whole, and spoken alt text
// asked for in a language the speech engine does not speak, or where it could
// not start (#1979). Once per TeX.
import type { ContentWarning, VDTBlock, VDTDocument } from '../../vdt.js';
import { mathMLOf } from '../../math/mathml.js';
import { mathSpeechError, mathSpeechLocale } from '../../math/speech.js';
import { resolvedLocale } from '../config.js';
import { applyMathMLInput } from '../../math/mathmlInput/pass.js';

/** What a `math` warning reports. */
export type MathProblem = 'macroUnknown' | 'mathmlUnsupported' | 'speechUnavailable' | 'speechFallback' | 'mathmlInvalid' | 'mathmlContentOnly' | 'mathmlElement';

/** The `math` warnings of the MathML written in a text (#2105): elements
 *  that are not well-formed, Content MathML without a form to draw, and
 *  elements read as their content alone. `offset`: where `body` begins in
 *  the document. Once per element and problem. */
export function mathMLInputWarnings(body: string, offset = 0): ContentWarning[] {
  const read = applyMathMLInput(body);
  if (!read) return [];
  return read.issues.map((i) => ({ kind: 'math' as const, problem: i.problem, name: i.name, ...(i.tex !== undefined ? { text: i.tex } : {}), sourceStart: i.sourceStart + offset, sourceEnd: i.sourceEnd + offset }));
}

/** The `math` warnings of the formulas `doc` sets. `hasMath` may be passed
 *  as `false` by the pass when the chapter contains no math blocks or
 *  inline formulas, skipping the page/segment walk altogether (#2228). */
export function mathWarnings(
  doc: VDTDocument,
  sourceRangeOf?: (contentIndex: number) => { start: number; end: number } | undefined,
  hasMath = true,
): ContentWarning[] {
  const math = doc.config.math;
  if (!math?.enabled) return [];
  const out: ContentWarning[] = [];
  const locale = math.speech?.locale ?? resolvedLocale(doc.config);
  if (math.altText === 'speech' && !mathSpeechLocale(locale)) {
    out.push({ kind: 'math', problem: 'speechUnavailable', name: locale, pageIndex: 0 });
  } else if (math.altText === 'speech' && mathSpeechError() !== null) {
    out.push({ kind: 'math', problem: 'speechFallback', name: mathSpeechError()!, pageIndex: 0 });
  }
  if (!hasMath) return out;
  const mathml = math.output?.html !== 'svg' || math.output?.epub !== 'svg';
  const seen = new Set<string>();
  const record = (tex: string, display: boolean, block: VDTBlock, pageIndex: number): void => {
    if (seen.has(tex)) return;
    seen.add(tex);
    const ml = mathMLOf(tex, display);
    if (!ml) return;
    const range = block.contentIndex !== undefined ? sourceRangeOf?.(block.contentIndex) : undefined;
    const at = { pageIndex, text: tex, ...(range ? { sourceStart: range.start, sourceEnd: range.end } : {}) };
    for (const name of ml.unknownMacros) out.push({ kind: 'math', problem: 'macroUnknown', name, ...at });
    if (mathml && ml.unsupported.length > 0) out.push({ kind: 'math', problem: 'mathmlUnsupported', name: ml.unsupported.join(', '), ...at });
  };
  const scanBlock = (block: VDTBlock, pageIndex: number): void => {
    if (block.mathRender && !block.mathRender.error) record(block.mathRender.tex, true, block, pageIndex);
    const lines = block.lines;
    if (!lines) return;
    for (let li = 0; li < lines.length; li++) {
      const segs = lines[li]!.segments;
      if (!segs) continue;
      for (let si = 0; si < segs.length; si++) {
        const seg = segs[si]!;
        if (seg.kind === 'math' && seg.mathRender && !seg.mathRender.error) record(seg.mathRender.tex, false, block, pageIndex);
      }
    }
  };
  for (let pageIndex = 0; pageIndex < doc.pages.length; pageIndex++) {
    const page = doc.pages[pageIndex]!;
    for (let ci = 0; ci < page.columns.length; ci++) {
      const blocks = page.columns[ci]!.blocks;
      for (let bi = 0; bi < blocks.length; bi++) scanBlock(blocks[bi]!, pageIndex);
    }
    const floats = page.floats;
    if (floats) {
      for (let bi = 0; bi < floats.length; bi++) scanBlock(floats[bi]!, pageIndex);
    }
  }
  return out;
}

/** The message of a `math` warning. */
export function mathWarningText(w: Extract<ContentWarning, { kind: 'math' }>): string {
  const what = w.text !== undefined ? `The formula "${w.text.length > 60 ? `${w.text.slice(0, 57)}…` : w.text}"` : 'A formula';
  switch (w.problem) {
    case 'macroUnknown':
      return `${what} uses ${w.name}, which is neither a TeX command MathJax knows nor one of math.macros — it prints in red; define it in math.macros or correct its name`;
    case 'mathmlUnsupported':
      return `${what} writes MathML outside MathML Core (${w.name}), which browsers and EPUB reading systems may not read — its drawing is unaffected; rewrite it, or set math.output to 'svg' for that output`;
    case 'speechUnavailable':
      return `Formulas are to be named by speech (math.altText: 'speech'), but the speech engine does not speak "${w.name}" — they are named by their TeX; set math.speech.locale to one of en, es, ca, fr, de, it, da, nb, nn, sv, af, hi, ko`;
    case 'mathmlInvalid':
      return `A MathML formula cannot be read (${w.name}) — it prints as text; close every element it opens, in order`;
    case 'mathmlContentOnly':
      return `A MathML formula is written in Content MathML (<${w.name}>) with no presentation form and no TeX annotation — it prints in red; write it in presentation MathML or TeX, or add an <annotation encoding="application/x-tex">`;
    case 'mathmlElement':
      return `${what} comes from MathML with <${w.name}>, an element Postext does not read — its content is set without it; check the formula`;
    case 'speechFallback':
      return `Formulas are to be named by speech (math.altText: 'speech'), but the speech engine could not start here (${w.name}) — they are named by their TeX; let it fetch its rules (from esm.sh, or the address SREfeature.json gives)`;
  }
}
