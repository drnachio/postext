'use client';

import { useMemo } from 'react';
import {
  authoredSpotColors,
  spotInks,
  spotsThroughInkTable,
  type PdfColorSpace,
  type PostextConfig,
  type Resource,
  type ResolvedPrintConfig,
  type VDTDocument,
} from 'postext';
import type { PrintChecks } from 'postext/session';
import type { PdfFontCheck } from '../../controls/fonts/pdfFontWarnings.js';
import { preflightScope } from '../../print/preflightScope.js';
import { masterReports, preflightInputs } from '../../print/preflightInputs.js';
import { collectPreflightWarnings, pdfFontWarnings, printWarnings } from '../../warnings/compute.js';
import type { Warning } from '../../warnings/types.js';

/** Preflight findings that hold for the whole job: the same from every
 *  chapter, so shown once. */
const ONCE_PER_BOOK = new Set(['spotInks', 'spotInkConflict', 'spotInkName', 'spotInkSimilar', 'inkLimit']);

export type PdfCheckPages = readonly VDTDocument[] | PrintChecks;

export interface PdfCheckData {
  print: ResolvedPrintConfig;
  colorSpace: PdfColorSpace;
  cutLines: boolean;
  /** The preflight ran (the book is set up for print). */
  preflightRan: boolean;
  /** The preflight's findings on the rendered pages, and the PDF's font
   *  warnings. */
  findings: Warning[];
  /** The spot inks the book paints in. */
  bookSpotInks: string[];
}

/** What the check of a PDF sets the file against: the configuration and
 *  resources it was rendered from, the preflight on its pages, and its
 *  font warnings. Worked out only while the check is open. */
export function usePdfCheck(open: boolean, config: PostextConfig, resources: readonly Resource[], pages: () => PdfCheckPages, fontChecks: readonly PdfFontCheck[]): PdfCheckData | null {
  return useMemo(() => (open ? pdfCheckData(config, resources, pages(), fontChecks) : null), [open, config, resources, pages, fontChecks]);
}

/** {@link usePdfCheck}'s work, for a caller outside React (the WebMCP
 *  check). */
export function pdfCheckData(config: PostextConfig, resources: readonly Resource[], pages: PdfCheckPages, fontChecks: readonly PdfFontCheck[]): PdfCheckData {
  const docs = 'issues' in pages ? [] : pages;
  const scope = preflightScope(config, docs[0]?.config.page.cutLines.enabled);
  const { print, colorSpace, cutLines, press, needsPages } = scope;
  const preflightRan = press && needsPages;
  const inputs = docs.length ? preflightInputs(config.print, resources) : undefined;
  const warnings = 'issues' in pages
    ? printWarnings(pages.issues, index => pages.pageNumbers[index - pages.pageIndexOffset] ?? index + 1,
      config, resources, scope, masterReports(print, resources))
    : inputs ? docs.flatMap(doc => collectPreflightWarnings(doc, config, resources, inputs)) : [];
  const once = new Set<string>();
  const findings: Warning[] = [];
  for (const w of warnings) {
    if (w.payload.kind === 'preflight' && ONCE_PER_BOOK.has(w.payload.check.kind)) {
      // Ink limits are per colour and page; the rich-black recipe's is
      // the job's.
      if (w.payload.check.kind !== 'inkLimit' || w.payload.check.color === 'rich-black') {
        const key = JSON.stringify(w.payload.check);
        if (once.has(key)) continue;
        once.add(key);
      }
    }
    findings.push(w);
  }
  findings.push(...pdfFontWarnings(fontChecks));
  // The inks the pages paint, as the preflight found them; without a
  // preflight, the ones the configuration defines.
  const used = findings.flatMap((w) => (w.payload.kind === 'preflight' && w.payload.check.kind === 'spotInks' ? w.payload.check.inks : []));
  const bookSpotInks = preflightRan ? used : spotInks(spotsThroughInkTable(authoredSpotColors(config), new Map(), print.inks).spots.values()).inks.map((i) => i.name);
  return { print, colorSpace, cutLines, preflightRan, findings, bookSpotInks };
}
