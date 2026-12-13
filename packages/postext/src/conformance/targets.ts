// What `pdfGeneration.conformance` asks of the PDF (#1962): the PDF/A part
// and level, PDF/UA-1 or PDF/UA-2 (#1995), and the combinations no file
// can meet. Pure.

import type { PdfConformance, PdfGenerationConfig, PdfXStandard } from '../types.js';

/** Every conformance target, in the order the settings list them. */
export const PDF_CONFORMANCE_TARGETS: readonly PdfConformance[] = [
  'pdfa-1b', 'pdfa-1a', 'pdfa-2b', 'pdfa-2u', 'pdfa-2a', 'pdfa-3b', 'pdfa-3u', 'pdfa-3a', 'pdfa-4', 'pdfa-4f', 'pdfua-1', 'pdfua-2',
];

/** A PDF/A target read: its part (1, 2, 3, 4) and conformance level (`b`,
 *  `u`, `a`; part 1 only `b` and `a`; for part 4 `''` or `f`). */
export interface PdfATarget {
  id: PdfConformance;
  part: 1 | 2 | 3 | 4;
  level: 'a' | 'b' | 'u' | 'f' | '';
}

/** What a file meets: at most one PDF/A target, and whether it is PDF/UA
 *  (part 1, or part 2 when `pdfua2` is set). */
export interface PdfConformanceTargets {
  pdfa?: PdfATarget;
  pdfua: boolean;
  /** PDF/UA-2 (ISO 14289-2, #1995): PDF 2.0 tagging, with PDF/A-4 or no
   *  PDF/A. Set only when true; implies `pdfua`. */
  pdfua2?: boolean;
}

/** One target read, or undefined for a word that names none. */
export function pdfATarget(id: string): PdfATarget | undefined {
  const m = /^pdfa-([1234])([abuf]?)$/.exec(id);
  if (!m || !(PDF_CONFORMANCE_TARGETS as readonly string[]).includes(id)) return undefined;
  return { id: id as PdfConformance, part: Number(m[1]) as PdfATarget['part'], level: m[2] as PdfATarget['level'] };
}

const isUa = (id: string): boolean => id === 'pdfua-1' || id === 'pdfua-2';

/** The targets of a list: the first PDF/A one (a file is one part at one
 *  level), and PDF/UA (part 2 when the list names it). Unknown words are
 *  left out. */
export function pdfConformanceTargets(list: readonly string[] | undefined): PdfConformanceTargets {
  let pdfa: PdfATarget | undefined;
  let pdfua = false;
  let pdfua2 = false;
  for (const id of list ?? []) {
    if (isUa(id)) {
      pdfua = true;
      if (id === 'pdfua-2') pdfua2 = true;
    } else pdfa ??= pdfATarget(id);
  }
  return pdfua2 ? { pdfa, pdfua, pdfua2 } : { pdfa, pdfua };
}

/** Whether the targets need the file tagged: a level `a`, or PDF/UA. */
export function conformanceNeedsTags(t: PdfConformanceTargets): boolean {
  return t.pdfua || t.pdfa?.level === 'a';
}

/** Whether a PDF/A part takes attachments of any kind (3 and 4f; part 1
 *  takes no embedded file at all). */
export function pdfAAllowsAttachments(t: PdfATarget | undefined): boolean {
  return !!t && (t.part === 3 || (t.part === 4 && t.level === 'f'));
}

/** A combination the file cannot meet as asked, and what the writer does. */
export type PdfConformanceProblem =
  /** A word that names no target: left out. */
  | 'unknown'
  /** Two PDF/A targets: the first is kept. */
  | 'twoPdfA'
  /** PDF/A-4 (PDF 2.0) with PDF/UA-1 (PDF 1.7 at most): PDF/UA is kept,
   *  PDF/A-4 left out (`pdfua-2` declares both, #1995). */
  | 'pdfA4WithUa1'
  /** `pdfua-1` and `pdfua-2` both: a file meets one part, PDF/UA-2 is kept. */
  | 'twoPdfUa'
  /** PDF/UA-2 (PDF 2.0) with PDF/A part 1, 2 or 3 (PDF 1.4 or 1.7): PDF/A
   *  is kept and the file tagged as PDF/UA-1. */
  | 'pdfUa2WithEarlierPdfA'
  /** PDF/UA-2 with a PDF/X standard (PDF 1.4 or 1.6): PDF/X is kept and the
   *  file tagged as PDF/UA-1. */
  | 'pdfUa2WithPdfX'
  /** PDF/A-4 with a PDF/X standard (PDF 1.4 or 1.6): PDF/X is kept, PDF/A-4 left out. */
  | 'pdfA4WithPdfX'
  /** `accessible: false` with a target that needs tags: the file is tagged. */
  | 'untagged'
  /** `archive.attach` with a part that takes no attachments (2, 4): none is attached. */
  | 'attachNotAllowed'
  /** `formulaMathML` `'associated'` or `'structure'` in a file that is not
   *  PDF/UA-2 (#1976): PDF/UA-1 has no place for MathML, the formulas
   *  keep their `/Alt` only. */
  | 'mathmlWithoutUa2'
  /** `formulaMathML: 'associated'` with PDF/A-4, which takes no
   *  attachment: the MathML goes in as structure elements. */
  | 'mathmlFileWithPdfA4';

export interface PdfConformanceIssue {
  problem: PdfConformanceProblem;
  /** The target (or attachment list) the problem is about. */
  value: string;
}

/** The combinations of `pdfGeneration` (and `print.standard`) no file can
 *  meet, in the order the writer settles them. */
export function pdfConformanceIssues(gen: PdfGenerationConfig | undefined, pdfx: PdfXStandard | undefined): PdfConformanceIssue[] {
  const list = gen?.conformance ?? [];
  const out: PdfConformanceIssue[] = [];
  let pdfa: PdfATarget | undefined;
  for (const id of list) {
    if (isUa(id)) continue;
    const t = pdfATarget(id);
    if (!t) out.push({ problem: 'unknown', value: String(id) });
    else if (pdfa) out.push({ problem: 'twoPdfA', value: id });
    else pdfa = t;
  }
  const ua2 = list.includes('pdfua-2');
  const ua1 = list.includes('pdfua-1');
  const ua = ua1 || ua2;
  const withPdfX = !!pdfx && pdfx !== 'none';
  if (ua1 && ua2) out.push({ problem: 'twoPdfUa', value: 'pdfua-1' });
  if (pdfa?.part === 4 && ua1 && !ua2) out.push({ problem: 'pdfA4WithUa1', value: pdfa.id });
  else if (pdfa?.part === 4 && withPdfX) out.push({ problem: 'pdfA4WithPdfX', value: pdfa.id });
  if (ua2 && pdfa && pdfa.part < 4) out.push({ problem: 'pdfUa2WithEarlierPdfA', value: 'pdfua-2' });
  else if (ua2 && withPdfX) out.push({ problem: 'pdfUa2WithPdfX', value: 'pdfua-2' });
  if (gen?.accessible === false && (ua || pdfa?.level === 'a')) out.push({ problem: 'untagged', value: ua2 ? 'pdfua-2' : ua1 ? 'pdfua-1' : pdfa!.id });
  const attach = gen?.archive?.attach ?? [];
  if (attach.length > 0 && pdfa && !pdfAAllowsAttachments(pdfa)) out.push({ problem: 'attachNotAllowed', value: attach.join(', ') });
  const mathml = gen?.formulaMathML;
  if (mathml === 'associated' || mathml === 'structure') {
    const settled = settledConformance(gen, pdfx);
    if (!settled.pdfua2) out.push({ problem: 'mathmlWithoutUa2', value: mathml });
    else if (mathml === 'associated' && settled.pdfa?.id === 'pdfa-4') out.push({ problem: 'mathmlFileWithPdfA4', value: mathml });
  }
  return out;
}

/** Where the formulas' MathML goes in a file meeting `targets`
 *  (`pdfGeneration.formulaMathML`, #1976): an associated file, structure
 *  elements, or nowhere. Only PDF/UA-2 carries it; `'auto'` writes the
 *  file except in PDF/A-4, `'associated'` writes structure elements
 *  there. */
export function formulaMathMLMode(gen: PdfGenerationConfig | undefined, targets: PdfConformanceTargets): 'associated' | 'structure' | 'none' {
  if (!targets.pdfua2) return 'none';
  const mode = gen?.formulaMathML ?? 'auto';
  const pdfa4 = targets.pdfa?.id === 'pdfa-4';
  if (mode === 'none' || mode === 'structure') return mode;
  if (mode === 'associated') return pdfa4 ? 'structure' : 'associated';
  return pdfa4 ? 'none' : 'associated';
}

/** The targets the writer meets once the issues are settled: what
 *  {@link pdfConformanceIssues} says it keeps. */
export function settledConformance(gen: PdfGenerationConfig | undefined, pdfx: PdfXStandard | undefined): PdfConformanceTargets {
  const t = pdfConformanceTargets(gen?.conformance);
  const withPdfX = !!pdfx && pdfx !== 'none';
  // PDF/UA-2 needs PDF 2.0: with an earlier PDF/A part or PDF/X the file is
  // tagged as PDF/UA-1.
  if (t.pdfua2 && ((t.pdfa && t.pdfa.part < 4) || withPdfX)) delete t.pdfua2;
  if (t.pdfa?.part === 4 && ((t.pdfua && !t.pdfua2) || withPdfX)) return t.pdfua2 ? { pdfua: true, pdfua2: true } : { pdfua: t.pdfua };
  return t;
}
