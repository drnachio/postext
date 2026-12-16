// The print and contrast findings as the Checks panel lists them
// (split out of warnings/types.ts).
import type { ContrastIssue, PreflightIssue, PreflightSeverity } from 'postext';

export type { ArticleMetadataPayload, ArticleWarningPayload, JatsCheckPayload } from './article.js';
export type { GlossaryMarginPayload, GlossaryUnmarkedPayload } from './glossary.js';

/** `Omit` over each member of a union. */
type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;

/** One contrast finding as the Checks panel lists it. */
export type ContrastCheck = DistributiveOmit<ContrastIssue, 'rect' | 'sourceStart' | 'sourceEnd' | 'pageIndex'>;

/** One preflight finding as the Checks panel lists it. */
export type PreflightCheck =
  | DistributiveOmit<PreflightIssue, 'rect' | 'sourceStart' | 'sourceEnd' | 'pageIndex'>
  | { kind: 'masterFonts'; severity: PreflightSeverity; name: string; fonts: string[] }
  | { kind: 'masterRgb'; severity: PreflightSeverity; name: string }
  | { kind: 'masterTransparency'; severity: PreflightSeverity; name: string; x1a: boolean }
  /** Spot inks of a placed PDF (an Illustrator file) the job does not print
   *  as they are named (`placedInkProblems`). */
  | { kind: 'masterInks'; severity: PreflightSeverity; name: string; problem: 'offPlates' | 'renamed' | 'unknown'; inks: string[] };

/** Where in a resource a stack, a citation or an operator break lies
 *  (#1542): its caption, its note or a table cell (row and column from 0).
 *  Absent on a warning of the running text. */
export interface SnippetPlace {
  resourceId: string;
  part: 'caption' | 'note' | 'cell';
  cell?: { row: number; col: number };
}

/** What PDF/A and PDF/UA (#1962) report to the Checks panel: a
 *  `pdfGeneration.conformance` no file can meet (the engine's config
 *  warning: `problem` its `suggestion`, `value` the target, `used` what
 *  the writer keeps), and what the last PDF written changed or left out
 *  for its targets (`stale`: the book has changed since that PDF). */
export type ConformanceWarningPayload =
  | { kind: 'pdfConformanceConflict'; path: string; value: string; used: string; suggestion?: string }
  | { kind: 'pdfArchive'; problem: 'formScript' | 'attachmentSkipped' | 'attachmentMissing' | 'placedPdf' | 'transparency'; value?: string; count?: number; stale?: true };

/** A code listing's callout markers and the ordered list after it do not
 *  match (#2010): `number` names the marker or item, `line` a fence line. */
/** A text of a composed page's decoration that a frame's content meets
 *  (#2276): the frame's text on it, or its fill or picture over it.
 *  `page` is the book page; `element` the decoration text element
 *  (`elementPath` its JSON pointer); `decorationText` and `text` the first
 *  words of each. */
export interface DecorationOverlapPayload {
  kind: 'decorationOverlap';
  template: string;
  frame: string;
  fenceIndex: number;
  page: number;
  configPath: string;
  element: string;
  elementPath?: string;
  decorationText: string;
  text?: string;
  overlapMm2: number;
  locale?: string;
}

export interface CodeCalloutPayload {
  kind: 'codeCallout';
  problem: 'missingItem' | 'orphanItem' | 'noList' | 'outOfOrder' | 'mixedNumbering' | 'lineOutOfRange';
  number?: number;
  line?: number;
  lang?: string;
}
