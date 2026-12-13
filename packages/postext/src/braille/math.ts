// Formulas in braille (#1977): the Nemeth Code from the speech engine's
// braille modality (./math/speech.ts), between UEB's Nemeth switch
// indicators, or the formula's TeX written in the text's code.

import { BLANK, isEightDot } from './cells.js';
import type { CodeTable } from './codes.js';
import { translateText, type TranslateReport } from './translate.js';
import { initMathEngine } from '../math/engine.js';
import { mathBraille } from '../math/speech.js';
import type { BrailleMathCode } from '../types.js';

/** A formula's key in the map {@link brailleFormulas} fills. */
export const formulaKey = (tex: string, display: boolean): string => `${display ? 'D' : 'I'}|${tex}`;

export interface FormulaJob {
  formulas: readonly { tex: string; display: boolean }[];
  mathCode: BrailleMathCode;
  table: CodeTable;
  report: TranslateReport;
  /** A formula the speech engine could not write in Nemeth. */
  fallback(tex: string, why: string): void;
}

/** The TeX, uncontracted, in the text's code. */
const latexCells = (tex: string, table: CodeTable, report: TranslateReport): string => translateText(tex.trim(), { table, grade: 1, report });

/** Every formula's cells, by {@link formulaKey}. Nemeth needs the maths
 *  engine (for the MathML) and the speech engine; a formula neither can
 *  write is written as its TeX. */
export async function brailleFormulas(job: FormulaJob): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  const { table, report } = job;
  let engine: string | null = null;
  if (job.mathCode === 'nemeth' && job.formulas.length > 0) {
    try {
      await initMathEngine();
    } catch (e) {
      engine = (e as Error).message || 'the maths engine did not load';
    }
  }
  for (const { tex, display } of job.formulas) {
    const key = formulaKey(tex, display);
    if (out.has(key)) continue;
    if (job.mathCode === 'latex') {
      out.set(key, latexCells(tex, table, report));
      continue;
    }
    let cells: string | null = null;
    let why = engine;
    if (!why) {
      try {
        cells = await mathBraille(tex, display, 'nemeth');
        if (!cells) why = 'the formula does not parse';
      } catch (e) {
        why = (e as Error).message || 'the speech engine did not load';
        engine = why;
      }
    }
    if (!cells || [...cells].some(isEightDot)) {
      job.fallback(tex, why ?? 'the braille has eight-dot cells');
      out.set(key, latexCells(tex, table, report));
      continue;
    }
    const nemeth = cells.replace(/ /g, BLANK);
    out.set(key, table.nemeth ? `${table.nemeth.open}${BLANK}${nemeth}${BLANK}${table.nemeth.close}` : nemeth);
  }
  return out;
}
