// The warnings of accessible maths (#1959): formulas whose MathML a screen
// reader or an EPUB reading system will not get whole, and spoken alt text
// asked for in a language the speech engine does not speak, or where it could
// not start (#1979). Once per TeX.
import type { ContentWarning, VDTBlock, VDTDocument } from '../../vdt.js';
import { mathMLOf } from '../../math/mathml.js';
import { mathSpeechError, mathSpeechLocale } from '../../math/speech.js';
import { resolvedLocale } from '../config.js';

/** What a `math` warning reports. */
export type MathProblem = 'macroUnknown' | 'mathmlUnsupported' | 'speechUnavailable' | 'speechFallback';

/** The `math` warnings of the formulas `doc` sets. */
export function mathWarnings(
  doc: VDTDocument,
  sourceRangeOf?: (contentIndex: number) => { start: number; end: number } | undefined,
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
  const mathml = math.output?.html !== 'svg' || math.output?.epub !== 'svg';
  const seen = new Set<string>();
  doc.pages.forEach((page, pageIndex) => {
    const blocks: VDTBlock[] = [...page.columns.flatMap((c) => c.blocks), ...(page.floats ?? [])];
    for (const block of blocks) {
      const formulas: { tex: string; display: boolean }[] = [];
      if (block.mathRender && !block.mathRender.error) formulas.push({ tex: block.mathRender.tex, display: true });
      for (const line of block.lines ?? []) {
        for (const seg of line.segments ?? []) {
          if (seg.kind === 'math' && seg.mathRender && !seg.mathRender.error) formulas.push({ tex: seg.mathRender.tex, display: false });
        }
      }
      for (const f of formulas) {
        if (seen.has(f.tex)) continue;
        seen.add(f.tex);
        const ml = mathMLOf(f.tex, f.display);
        if (!ml) continue;
        const range = block.contentIndex !== undefined ? sourceRangeOf?.(block.contentIndex) : undefined;
        const at = { pageIndex, text: f.tex, ...(range ? { sourceStart: range.start, sourceEnd: range.end } : {}) };
        for (const name of ml.unknownMacros) out.push({ kind: 'math', problem: 'macroUnknown', name, ...at });
        if (mathml && ml.unsupported.length > 0) out.push({ kind: 'math', problem: 'mathmlUnsupported', name: ml.unsupported.join(', '), ...at });
      }
    }
  });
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
    case 'speechFallback':
      return `Formulas are to be named by speech (math.altText: 'speech'), but the speech engine could not start here (${w.name}) — they are named by their TeX; let it fetch its rules (from esm.sh, or the address SREfeature.json gives)`;
  }
}
