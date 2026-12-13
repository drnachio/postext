// The Checks panel's PDF/A and PDF/UA lines (#1962).

import { describe, expect, it } from 'vitest';
import { DEFAULT_LABELS } from '../../types/defaultLabels.js';
import { warningCategory } from '../../warnings/categories.js';
import { pdfArchiveWarning } from '../../warnings/compute.js';
import { conformanceDetail, pdfArchiveTitle } from './conformanceDetails.js';

describe('conformance warnings', () => {
  it('reads the engine problem word of a conflict', () => {
    const detail = conformanceDetail({ kind: 'pdfConformanceConflict', path: 'pdfGeneration.conformance', value: 'pdfa-4', used: 'pdfua-1', suggestion: 'pdfA4WithUa1' }, DEFAULT_LABELS);
    expect(detail).toBe(`pdfGeneration.conformance — ${DEFAULT_LABELS.warningsPdfConformanceA4WithUaDetail}`);
    const unknown = conformanceDetail({ kind: 'pdfConformanceConflict', path: 'pdfGeneration.conformance', value: 'pdfa-9', used: '', suggestion: 'unknown' }, DEFAULT_LABELS);
    expect(unknown).toContain('"pdfa-9"');
    // #1995: PDF/UA-2 on an earlier PDF version.
    const ua2 = conformanceDetail({ kind: 'pdfConformanceConflict', path: 'pdfGeneration.conformance', value: 'pdfua-2', used: 'pdfua-1', suggestion: 'pdfUa2WithEarlierPdfA' }, DEFAULT_LABELS);
    expect(ua2).toBe(`pdfGeneration.conformance — ${DEFAULT_LABELS.warningsPdfConformanceUa2WithEarlierPdfADetail}`);
    // #1976: MathML without PDF/UA-2, a MathML file with PDF/A-4.
    const ml = conformanceDetail({ kind: 'pdfConformanceConflict', path: 'pdfGeneration.formulaMathML', value: 'structure', used: 'none', suggestion: 'mathmlWithoutUa2' }, DEFAULT_LABELS);
    expect(ml).toBe(`pdfGeneration.formulaMathML — ${DEFAULT_LABELS.warningsPdfConformanceMathmlWithoutUa2Detail}`);
    const file = conformanceDetail({ kind: 'pdfConformanceConflict', path: 'pdfGeneration.formulaMathML', value: 'associated', used: 'structure', suggestion: 'mathmlFileWithPdfA4' }, DEFAULT_LABELS);
    expect(file).toBe(`pdfGeneration.formulaMathML — ${DEFAULT_LABELS.warningsPdfConformanceMathmlFileWithPdfA4Detail}`);
  });
  it('turns a PDF/A writer warning into a Checks entry, once per kind', () => {
    const w = pdfArchiveWarning({ kind: 'pdfaFormScript', count: 3, message: '' }, true);
    expect(w).toEqual({ id: 'pdf-pdfaFormScript', payload: { kind: 'pdfArchive', problem: 'formScript', count: 3, stale: true } });
    if (w.payload.kind !== 'pdfArchive') throw new Error('kind');
    expect(pdfArchiveTitle(w.payload, DEFAULT_LABELS)).toBe(DEFAULT_LABELS.warningsPdfaFormScriptTitle);
    expect(conformanceDetail(w.payload, DEFAULT_LABELS)).toContain('3 form fields');
    expect(conformanceDetail(w.payload, DEFAULT_LABELS)).toContain(DEFAULT_LABELS.warningsPdfFontStale);
  });
  it('names the transparency PDF/A-1 flattened (#1994)', () => {
    const w = pdfArchiveWarning({ kind: 'pdfaTransparency', count: 4, message: '' });
    expect(w).toEqual({ id: 'pdf-pdfaTransparency', payload: { kind: 'pdfArchive', problem: 'transparency', count: 4 } });
    if (w.payload.kind !== 'pdfArchive') throw new Error('kind');
    expect(pdfArchiveTitle(w.payload, DEFAULT_LABELS)).toBe(DEFAULT_LABELS.warningsPdfaTransparencyTitle);
    expect(conformanceDetail(w.payload, DEFAULT_LABELS)).toContain('so 4 translucent colours');
  });
  it('files the config conflict with the settings and the writer warnings with the preflight', () => {
    expect(warningCategory('pdfConformanceConflict')).toBe('design');
    expect(warningCategory('pdfArchive')).toBe('preflight');
  });
});
