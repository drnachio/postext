// What `pdfGeneration.conformance` asks of the PDF (#1962): the PDF/A part
// and level, PDF/UA-1, and the combinations no file can meet. Pure.

import type { PdfConformance, PdfGenerationConfig, PdfXStandard } from '../types.js';

/** Every conformance target, in the order the settings list them. */
export const PDF_CONFORMANCE_TARGETS: readonly PdfConformance[] = [
  'pdfa-1b', 'pdfa-1a', 'pdfa-2b', 'pdfa-2u', 'pdfa-2a', 'pdfa-3b', 'pdfa-3u', 'pdfa-3a', 'pdfa-4', 'pdfa-4f', 'pdfua-1',
];

/** A PDF/A target read: its part (1, 2, 3, 4) and conformance level (`b`,
 *  `u`, `a`; part 1 only `b` and `a`; for part 4 `''` or `f`). */
export interface PdfATarget {
  id: PdfConformance;
  part: 1 | 2 | 3 | 4;
  level: 'a' | 'b' | 'u' | 'f' | '';
}

/** What a file meets: at most one PDF/A target, and whether it is PDF/UA-1. */
export interface PdfConformanceTargets {
  pdfa?: PdfATarget;
  pdfua: boolean;
}

/** One target read, or undefined for a word that names none. */
export function pdfATarget(id: string): PdfATarget | undefined {
  const m = /^pdfa-([1234])([abuf]?)$/.exec(id);
  if (!m || !(PDF_CONFORMANCE_TARGETS as readonly string[]).includes(id)) return undefined;
  return { id: id as PdfConformance, part: Number(m[1]) as PdfATarget['part'], level: m[2] as PdfATarget['level'] };
}

/** The targets of a list: the first PDF/A one (a file is one part at one
 *  level), and PDF/UA-1. Unknown words are left out. */
export function pdfConformanceTargets(list: readonly string[] | undefined): PdfConformanceTargets {
  let pdfa: PdfATarget | undefined;
  let pdfua = false;
  for (const id of list ?? []) {
    if (id === 'pdfua-1') pdfua = true;
    else pdfa ??= pdfATarget(id);
  }
  return { pdfa, pdfua };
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
  /** PDF/A-4 (PDF 2.0) with PDF/UA-1 (PDF 1.7 at most): PDF/UA is kept, PDF/A-4 left out. */
  | 'pdfA4WithUa1'
  /** PDF/A-4 with a PDF/X standard (PDF 1.4 or 1.6): PDF/X is kept, PDF/A-4 left out. */
  | 'pdfA4WithPdfX'
  /** `accessible: false` with a target that needs tags: the file is tagged. */
  | 'untagged'
  /** `archive.attach` with a part that takes no attachments (2, 4): none is attached. */
  | 'attachNotAllowed';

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
    if (id === 'pdfua-1') continue;
    const t = pdfATarget(id);
    if (!t) out.push({ problem: 'unknown', value: String(id) });
    else if (pdfa) out.push({ problem: 'twoPdfA', value: id });
    else pdfa = t;
  }
  const ua = list.includes('pdfua-1');
  if (pdfa?.part === 4 && ua) out.push({ problem: 'pdfA4WithUa1', value: pdfa.id });
  else if (pdfa?.part === 4 && pdfx && pdfx !== 'none') out.push({ problem: 'pdfA4WithPdfX', value: pdfa.id });
  if (gen?.accessible === false && (ua || pdfa?.level === 'a')) out.push({ problem: 'untagged', value: ua ? 'pdfua-1' : pdfa!.id });
  const attach = gen?.archive?.attach ?? [];
  if (attach.length > 0 && pdfa && !pdfAAllowsAttachments(pdfa)) out.push({ problem: 'attachNotAllowed', value: attach.join(', ') });
  return out;
}

/** The targets the writer meets once the issues are settled: what
 *  {@link pdfConformanceIssues} says it keeps. */
export function settledConformance(gen: PdfGenerationConfig | undefined, pdfx: PdfXStandard | undefined): PdfConformanceTargets {
  const t = pdfConformanceTargets(gen?.conformance);
  if (t.pdfa?.part === 4 && (t.pdfua || (pdfx && pdfx !== 'none'))) return { pdfua: t.pdfua };
  return t;
}
