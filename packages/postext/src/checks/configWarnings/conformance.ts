// `pdfGeneration.conformance` combinations no file can meet (#1962). Pure.

import type { PostextConfig } from '../../types.js';
import type { ConfigWarning } from '../../vdt.js';
import { pdfConformanceIssues, type PdfConformanceProblem } from '../../conformance/targets.js';

const USED: Record<PdfConformanceProblem, string> = {
  unknown: '',
  twoPdfA: '',
  pdfA4WithUa1: 'pdfua-1',
  twoPdfUa: 'pdfua-2',
  pdfUa2WithEarlierPdfA: 'pdfua-1',
  pdfUa2WithPdfX: 'pdfua-1',
  pdfA4WithPdfX: 'print.standard',
  untagged: 'accessible',
  attachNotAllowed: '',
  mathmlWithoutUa2: 'none',
  mathmlFileWithPdfA4: 'structure',
};

/** `pdfConformanceConflict`: one warning per issue, `value` the target and
 *  `used` what the writer keeps (empty when the value is left out). The
 *  problem is in `suggestion`. */
export function collectConformanceWarnings(config: PostextConfig): ConfigWarning[] {
  const issues = pdfConformanceIssues(config.pdfGeneration, config.print?.standard);
  return issues.map((i) => ({
    kind: 'pdfConformanceConflict',
    path: i.problem === 'attachNotAllowed' ? 'pdfGeneration.archive.attach'
      : i.problem === 'untagged' ? 'pdfGeneration.accessible'
      : i.problem === 'mathmlWithoutUa2' || i.problem === 'mathmlFileWithPdfA4' ? 'pdfGeneration.formulaMathML'
      : 'pdfGeneration.conformance',
    value: i.value,
    used: USED[i.problem],
    suggestion: i.problem,
  }));
}
