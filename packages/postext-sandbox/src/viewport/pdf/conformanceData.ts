// The conformance report of the PDF tab (#1996): what a PDF/A or PDF/UA
// file declares and holds, read back from its bytes on the PDF worker
// (`readArchiveReport`), with what the writer changed for its targets (its
// warnings), the setting each change comes from, a few catalog-level rules
// checked here, and the command that validates the book with veraPDF.
// Pure: the PDF tab, the WebMCP status and the tests share it.

import { pdfConformanceIssues, resolvePdfGenerationConfig, type PostextConfig } from 'postext';
import type { PdfArchiveAttachment, PdfArchiveReport, PdfWarning } from 'postext-pdf/worker';
import { isPdfArchiveCheck } from '../../controls/fonts/pdfFontWarnings.js';
import { pdfArchiveWarning } from '../../warnings/compute.js';
import type { WarningPayload } from '../../warnings/types.js';

/** A change or a combination the targets made, and the setting it comes
 *  from (a JSON pointer into the config). */
export interface ConformanceChange {
  payload: Extract<WarningPayload, { kind: 'pdfArchive' | 'pdfConformanceConflict' }>;
  setting: string;
}

export type ConformanceCheckId = 'identification' | 'xmp' | 'outputIntent' | 'fonts' | 'tagged' | 'lang' | 'title' | 'figureAlt' | 'relationship' | 'encryption';

export interface ConformanceCheck {
  id: ConformanceCheckId;
  ok: boolean;
  /** What failed, as the file says it (font names, a count). */
  detail?: string;
}

export interface ConformanceReportData {
  /** The targets the settings declare, as written there (`pdfa-2b`). */
  declared: string[];
  /** The standards the file's XMP declares (`PDF/A-2b`, `PDF/UA-1`). */
  written: string[];
  version?: string;
  changes: ConformanceChange[];
  attachments: PdfArchiveAttachment[];
  xmp?: string;
  structure?: PdfArchiveReport['structure'];
  lang?: string;
  checks: ConformanceCheck[];
  command: string;
}

/** `pdfa-2b` → `PDF/A-2b`, `pdfua-1` → `PDF/UA-1`. */
export function targetName(id: string): string {
  const a = /^pdfa-(\d)([a-z]?)$/.exec(id);
  if (a) return `PDF/A-${a[1]}${a[2]}`;
  const ua = /^pdfua-(\d)$/.exec(id);
  return ua ? `PDF/UA-${ua[1]}` : id;
}

/** The targets the config declares. */
export function declaredTargets(config: PostextConfig): string[] {
  return [...(resolvePdfGenerationConfig(config.pdfGeneration).conformance ?? [])];
}

/** The `postext pdf` command that writes the book with its targets and
 *  validates it with a local veraPDF: the book exported as `<base>.postext`
 *  from the Books panel. */
export function validateCommand(pdfFileName: string, declared: readonly string[]): string {
  const base = pdfFileName.replace(/\.pdf$/i, '') || 'book';
  const quote = (s: string) => (/^[\w.-]+$/.test(s) ? s : `"${s.replace(/(["\\$`])/g, '\\$1')}"`);
  const pdfa = declared.map((d) => /^pdfa-(\w+)$/.exec(d)?.[1]).find(Boolean);
  const pdfua = declared.map((d) => /^pdfua-(\d)$/.exec(d)?.[1]).find(Boolean);
  return [
    'postext pdf', quote(`${base}.postext`),
    ...(pdfa ? ['--pdfa', pdfa] : []),
    ...(pdfua ? ['--pdfua', pdfua] : []),
    '--validate', '-o', quote(`${base}.pdf`),
  ].join(' ');
}

const ARCHIVE_SETTING: Record<Extract<WarningPayload, { kind: 'pdfArchive' }>['problem'], string> = {
  transparency: '/pdfGeneration/archive/onConflict',
  formScript: '/pdfGeneration/archive/onConflict',
  attachmentSkipped: '/pdfGeneration/archive/attach',
  attachmentMissing: '/pdfGeneration/archive/attach',
  placedPdf: '/pdfGeneration/archive/onConflict',
};

/** What the targets changed: the combinations no file meets (from the
 *  config, as the Checks panel lists them) and what the writer changed or
 *  left out (its warnings), each with its setting. */
export function conformanceChanges(config: PostextConfig, warnings: readonly PdfWarning[]): ConformanceChange[] {
  const out: ConformanceChange[] = [];
  for (const issue of pdfConformanceIssues(config.pdfGeneration, config.print?.standard)) {
    const setting = issue.problem === 'attachNotAllowed' ? '/pdfGeneration/archive/attach'
      : issue.problem === 'untagged' ? '/pdfGeneration/accessible'
      : issue.problem === 'mathmlWithoutUa2' || issue.problem === 'mathmlFileWithPdfA4' ? '/pdfGeneration/formulaMathML'
      : '/pdfGeneration/conformance';
    out.push({ payload: { kind: 'pdfConformanceConflict', path: setting.slice(1).replaceAll('/', '.'), value: issue.value, used: '', suggestion: issue.problem }, setting });
  }
  const seen = new Set<string>();
  for (const w of warnings) {
    if (!isPdfArchiveCheck(w) || seen.has(w.kind)) continue;
    seen.add(w.kind);
    const { payload } = pdfArchiveWarning(w);
    if (payload.kind === 'pdfArchive') out.push({ payload, setting: ARCHIVE_SETTING[payload.problem] });
  }
  return out;
}

/** The standards the file declares. */
export function writtenTargets(report: PdfArchiveReport): string[] {
  return [
    ...(report.pdfa ? [`PDF/A-${report.pdfa.part}${report.pdfa.conformance?.toLowerCase() ?? ''}`] : []),
    ...(report.pdfua !== undefined ? [`PDF/UA-${report.pdfua}`] : []),
    ...(report.pdfx ? [report.pdfx] : []),
  ];
}

/** A few rules of PDF/A and PDF/UA Postext could break, read from the
 *  catalog: not a validation (veraPDF is), a quick look. */
export function conformanceChecks(declared: readonly string[], report: PdfArchiveReport): ConformanceCheck[] {
  const pdfa = declared.find((d) => d.startsWith('pdfa-'));
  const ua = declared.some((d) => d.startsWith('pdfua-'));
  const levelA = !!pdfa && /^pdfa-\da$/.test(pdfa);
  const written = writtenTargets(report);
  const wanted = declared.map(targetName);
  const missing = wanted.filter((t) => !written.includes(t));
  const checks: ConformanceCheck[] = [
    { id: 'identification', ok: missing.length === 0, ...(missing.length ? { detail: missing.join(', ') } : {}) },
    { id: 'xmp', ok: !!report.xmp },
  ];
  if (pdfa) checks.push({ id: 'outputIntent', ok: report.pdfaOutputIntent });
  checks.push({ id: 'fonts', ok: report.fontsNotEmbedded.length === 0, ...(report.fontsNotEmbedded.length ? { detail: report.fontsNotEmbedded.join(', ') } : {}) });
  if (ua || levelA) checks.push({ id: 'tagged', ok: report.marked && !!report.structure });
  if (ua) {
    checks.push({ id: 'lang', ok: !!report.lang });
    checks.push({ id: 'title', ok: !!report.title && report.displayDocTitle });
    const s = report.structure;
    if (s && s.figures > 0) checks.push({ id: 'figureAlt', ok: s.figuresWithAlt === s.figures, detail: `${s.figuresWithAlt}/${s.figures}` });
  }
  if (report.attachments.length > 0) {
    const without = report.attachments.filter((a) => !a.relationship).map((a) => a.name);
    checks.push({ id: 'relationship', ok: without.length === 0, ...(without.length ? { detail: without.join(', ') } : {}) });
  }
  checks.push({ id: 'encryption', ok: !report.encrypted });
  return checks;
}

/** The report of a PDF written with `config`: undefined when the config
 *  declares no conformance target. */
export function buildConformanceReport(input: {
  config: PostextConfig;
  warnings: readonly PdfWarning[];
  report: PdfArchiveReport | undefined;
  fileName: string;
}): ConformanceReportData | undefined {
  const declared = declaredTargets(input.config);
  if (declared.length === 0) return undefined;
  const r = input.report;
  return {
    declared,
    written: r ? writtenTargets(r) : [],
    ...(r ? { version: r.version } : {}),
    changes: conformanceChanges(input.config, input.warnings),
    attachments: r?.attachments ?? [],
    ...(r?.xmp ? { xmp: r.xmp } : {}),
    ...(r?.structure ? { structure: r.structure } : {}),
    ...(r?.lang ? { lang: r.lang } : {}),
    checks: r ? conformanceChecks(declared, r) : [],
    command: validateCommand(input.fileName, declared),
  };
}

/** The report as the WebMCP status carries it: the XMP cut short. */
export function conformanceStatus(data: ConformanceReportData, read: boolean): Record<string, unknown> {
  const { xmp, changes, ...rest } = data;
  return {
    ...rest,
    read,
    changes: changes.map((c) => ({ ...('problem' in c.payload ? { problem: c.payload.problem } : { conflict: c.payload.suggestion }), ...('value' in c.payload && c.payload.value ? { value: c.payload.value } : {}), ...('count' in c.payload && c.payload.count !== undefined ? { count: c.payload.count } : {}), setting: c.setting })),
    ...(xmp ? { xmp: xmp.length > 4000 ? `${xmp.slice(0, 4000)}…` : xmp } : {}),
    validator: 'https://demo.verapdf.org/',
  };
}

/** `12.4 KB`, `980 B`. */
export function formatBytes(n: number | undefined, locale: string): string {
  if (n === undefined) return '';
  if (n < 1024) return `${new Intl.NumberFormat(locale).format(n)} B`;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(n / 1024)} KB`;
}
