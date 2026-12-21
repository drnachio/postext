// The conformance targets of a render (#1962): read from the options and
// the config before the pages (a level `a` or PDF/UA tags the file), and
// written once everything else is.

import type { PDFDocument } from 'pdf-lib';
import { pdfConformanceIssues, settledConformance, conformanceNeedsTags, formulaMathMLMode, type PdfFormulaMathML, readArticle, readTdm, authorText, type ArticleMetadata, type PdfConformance, type PdfConformanceTargets, type PdfConformanceProblem, type VDTDocument, type ResolvedPrintConfig } from 'postext';
import { writeConformance, conformanceHeader, type ArchiveMeta } from '../../archive/pdfa.js';
import { archiveAttachments, type ArchiveSources } from '../../archive/attachments.js';
import { settlePdfA1 } from '../../archive/pdfa1.js';
import type { FlatScope } from '../../archive/flatten.js';
import type { PrintColorMode } from '../../print/colorMode.js';
import { pdfxVersionString } from '../../print/pdfx.js';
import { documentTitle, publicationLanguage, metadataString } from './metadata.js';
import type { PdfWarning } from './warnings.js';

/** What the render declares, once the combinations are settled. */
export interface RenderConformance {
  targets: PdfConformanceTargets;
  /** The file must be tagged. */
  tagged: boolean;
  onConflict: 'fix' | 'error';
  /** Where the formulas' MathML goes (#1976): only a PDF/UA-2 file
   *  carries it. */
  mathml: 'associated' | 'structure' | 'none';
}

const KEPT: Record<PdfConformanceProblem, string> = {
  unknown: 'it names no standard and is left out',
  twoPdfA: 'a file meets one PDF/A part: the first is kept',
  pdfA4WithUa1: 'PDF/A-4 is PDF 2.0 and PDF/UA-1 at most PDF 1.7: PDF/A-4 is left out (pdfua-2 declares both)',
  pdfA4WithPdfX: 'PDF/A-4 is PDF 2.0 and PDF/X an earlier version: PDF/A-4 is left out',
  twoPdfUa: 'a file meets one PDF/UA part: PDF/UA-2 is kept',
  pdfUa2WithEarlierPdfA: 'PDF/UA-2 is PDF 2.0 and this PDF/A part an earlier version: the file is tagged as PDF/UA-1',
  pdfUa2WithPdfX: 'PDF/UA-2 is PDF 2.0 and PDF/X an earlier version: the file is tagged as PDF/UA-1',
  untagged: 'the file is tagged all the same',
  attachNotAllowed: 'this PDF/A part takes no attachments: none is attached',
  mathmlWithoutUa2: 'only a PDF/UA-2 file carries MathML: the formulas keep their /Alt only',
  mathmlFileWithPdfA4: 'PDF/A-4 takes no attachment: the MathML goes in as structure elements',
};

const isMathMLProblem = (p: PdfConformanceProblem) => p === 'mathmlWithoutUa2' || p === 'mathmlFileWithPdfA4';

/** The targets of a render, with a warning (or, with `onConflict:
 *  'error'`, a throw) for each combination no file meets. */
export function renderConformance(
  options: { conformance?: PdfConformance[]; accessible?: boolean; formulaMathML?: PdfFormulaMathML },
  first: VDTDocument,
  print: ResolvedPrintConfig,
  warn: (w: PdfWarning) => void,
): RenderConformance {
  const gen = first.config.pdfGeneration;
  const asked = {
    ...gen,
    conformance: options.conformance ?? gen?.conformance ?? [],
    ...(options.accessible !== undefined ? { accessible: options.accessible } : {}),
    ...(options.formulaMathML !== undefined ? { formulaMathML: options.formulaMathML } : {}),
  };
  const onConflict = gen?.archive?.onConflict ?? 'fix';
  const issues = pdfConformanceIssues(asked, print.standard);
  const messages = issues.map((i) => `postext-pdf: ${isMathMLProblem(i.problem) ? 'formulaMathML' : 'conformance'} "${i.value}": ${KEPT[i.problem]}`);
  if (onConflict === 'error' && issues.length > 0) throw new Error(messages.join('\n'));
  issues.forEach((i, n) => warn({ kind: 'pdfConformanceConflict', value: i.value, message: messages[n]! }));
  const targets = settledConformance(asked, print.standard);
  return { targets, tagged: conformanceNeedsTags(targets), onConflict, mathml: formulaMathMLMode(asked, targets) };
}

const list = (v: unknown): string[] => {
  if (Array.isArray(v)) return v.map(metadataString).filter((s): s is string => !!s?.trim());
  const s = metadataString(v)?.trim();
  return s ? (Array.isArray(v) ? [s] : s.split(/[;,]/).map((x) => x.trim()).filter(Boolean)) : [];
};

/** The metadata a conformant file writes, from the front matter. */
export function archiveMeta(docs: readonly VDTDocument[]): ArchiveMeta {
  const m = docs[0]?.metadata ?? {};
  const authors = Array.isArray(m.author) ? list(m.author) : metadataString(m.author) ? [metadataString(m.author)!] : [];
  const one = (v: unknown) => metadataString(v)?.trim() || undefined;
  const lang = publicationLanguage(docs[0]);
  const meta: ArchiveMeta = { title: documentTitle(docs) };
  if (authors.length) meta.authors = authors;
  if (lang) meta.lang = lang;
  const description = one(m.description) ?? one(m.subtitle);
  if (description) meta.description = description;
  const keywords = list(m.keywords);
  if (keywords.length) meta.keywords = keywords;
  for (const key of ['publisher', 'rights', 'identifier'] as const) {
    const v = one(m[key]);
    if (v) meta[key] = v;
  }
  const tdm = readTdm(m);
  if (tdm) meta.tdm = tdm;
  const { article } = readArticle(m);
  return article ? withArticle(meta, article) : meta;
}

/** A journal article's metadata (#1964) over what the plain keys gave:
 *  its authors, DOI, journal, volume, issue and pages (PRISM), licence
 *  and abstract. A plain key the front matter sets keeps its value. */
function withArticle(meta: ArchiveMeta, a: ArticleMetadata): ArchiveMeta {
  const out: ArchiveMeta = { ...meta };
  if (a.authors.length) out.authors = a.authors.map(authorText);
  if (a.doi && !out.identifier) out.identifier = `doi:${a.doi}`;
  if (a.abstract && !out.description) out.description = a.abstract;
  if (a.keywords.length && !out.keywords) out.keywords = a.keywords;
  if (a.journal?.publisher && !out.publisher) out.publisher = a.journal.publisher;
  const rights = a.license?.statement ?? a.copyright?.statement ?? a.license?.type;
  if (rights && !out.rights) out.rights = rights;
  if (a.license?.url) out.webStatement = a.license.url;
  const prism: NonNullable<ArchiveMeta['prism']> = {
    ...(a.journal ? { aggregationType: 'journal', publicationName: a.journal.title } : {}),
    ...(a.journal?.issn?.print ? { issn: a.journal.issn.print } : {}),
    ...(a.journal?.issn?.electronic ? { eIssn: a.journal.issn.electronic } : {}),
    ...(a.volume ? { volume: a.volume } : {}),
    ...(a.issue ? { number: a.issue } : {}),
    ...(a.fpage ? { startingPage: a.fpage } : {}),
    ...(a.lpage ? { endingPage: a.lpage } : {}),
    ...(!a.fpage && a.elocation ? { pageRange: a.elocation } : {}),
    ...(a.doi ? { doi: a.doi, url: `https://doi.org/${a.doi}` } : {}),
  };
  if (Object.keys(prism).length) out.prism = prism;
  return out;
}

/** Write what the render declares, warn of what it changed, and say the
 *  header version the saved bytes take (undefined: as written). */
export function finishConformance(
  pdfDoc: PDFDocument,
  c: RenderConformance,
  input: {
    docs: readonly VDTDocument[];
    tagged: boolean;
    date?: Date;
    pages: number;
    printMode?: PrintColorMode;
    pdfx?: 'pdfx1a' | 'pdfx4';
    archiveSources?: ArchiveSources;
    /** PDF/A-1: the translucent colours the pages set over their paper,
     *  and the paper pictures are composited over. */
    flattened?: number;
    paper?: FlatScope['paper'];
    warn: (w: PdfWarning) => void;
  },
): '1.4' | '2.0' | undefined {
  const { warn } = input;
  // PDF/UA alone is the tagged file's own packet; PDF/X alone, writePdfX's.
  // PDF/UA-2 alone is PDF 2.0 (#1995).
  if (!c.targets.pdfa) return c.targets.pdfua2 ? '2.0' : undefined;
  // PDF/A-1 (#1994): no transparency is left (the pages are flushed).
  if (c.targets.pdfa.part === 1) {
    const fix = c.onConflict === 'fix';
    const report = settlePdfA1(pdfDoc, input.paper ?? { r: 1, g: 1, b: 1 }, fix);
    if (!fix && report.found.length > 0) {
      throw new Error(`postext-pdf: PDF/A-1 allows no transparency, and the file holds ${report.found.join(', ')}`);
    }
    const colours = input.flattened ?? 0;
    const total = colours + report.pictures + report.dropped;
    if (total > 0) {
      const set = [colours > 0 ? `${colours} translucent colour(s)` : '', report.pictures > 0 ? `${report.pictures} picture(s) with alpha` : ''].filter(Boolean);
      const parts = [
        set.length ? `${set.join(' and ')} were set over the paper` : '',
        report.dropped > 0 ? `${report.dropped} alpha state(s), soft mask(s) or blend mode(s) were dropped and paint opaque` : '',
      ].filter(Boolean);
      warn({ kind: 'pdfaTransparency', count: total, message: `postext-pdf: PDF/A-1 has no transparency, so ${parts.join('; ')}` });
    }
  }
  const attach = c.targets.pdfa ? input.docs[0]?.config.pdfGeneration?.archive?.attach ?? [] : [];
  const { files, missing } = archiveAttachments(attach, input.archiveSources);
  if (missing.length > 0) {
    warn({ kind: 'pdfaAttachmentMissing', value: missing.join(', '), message: `postext-pdf: archive.attach asks for ${missing.join(', ')}, which the render was not given (archiveSources)` });
  }
  const fixes = writeConformance(pdfDoc, {
    targets: c.targets,
    tagged: input.tagged,
    meta: archiveMeta(input.docs),
    ...(input.date ? { date: input.date } : {}),
    pages: input.pages,
    ...(input.printMode ? { printMode: input.printMode } : {}),
    ...(input.pdfx ? { pdfx: pdfxVersionString(input.pdfx) } : {}),
    attachments: files,
  });
  const problems: PdfWarning[] = [];
  if (fixes.formScripts > 0) {
    problems.push({ kind: 'pdfaFormScript', count: fixes.formScripts, message: `postext-pdf: PDF/A allows no JavaScript, so the format and calculation scripts of ${fixes.formScripts} form field(s) were dropped; the fields stay fillable` });
  }
  if (fixes.attachmentsSkipped.length > 0) {
    problems.push({ kind: 'pdfaAttachmentSkipped', value: fixes.attachmentsSkipped.join(', '), message: `postext-pdf: this PDF/A part takes no attachments, so ${fixes.attachmentsSkipped.length} file(s) were left out` });
  }
  if (c.onConflict === 'error' && problems.length > 0) throw new Error(problems.map((p) => ('message' in p ? p.message : '')).join('\n'));
  problems.forEach(warn);
  return conformanceHeader(c.targets);
}
