import { describe, it, expect } from 'vitest';
import {
  pdfConformanceTargets, pdfConformanceIssues, settledConformance, conformanceNeedsTags, pdfAAllowsAttachments,
  resolvePdfGenerationConfig, stripPdfGenerationDefaults, collectConfigWarnings,
} from '../../index.js';

// #1962: what pdfGeneration.conformance asks of the PDF.

describe('PDF conformance targets', () => {
  it('reads one PDF/A target and PDF/UA-1', () => {
    expect(pdfConformanceTargets(['pdfa-2u', 'pdfua-1'])).toEqual({ pdfa: { id: 'pdfa-2u', part: 2, level: 'u' }, pdfua: true });
    expect(pdfConformanceTargets(['pdfa-4'])).toEqual({ pdfa: { id: 'pdfa-4', part: 4, level: '' }, pdfua: false });
    expect(pdfConformanceTargets(['pdfa-1b'])).toEqual({ pdfa: { id: 'pdfa-1b', part: 1, level: 'b' }, pdfua: false });
    expect(pdfConformanceTargets(['pdfa-1u' as never])).toEqual({ pdfua: false });
  });

  it('knows which targets tag the file and which take attachments', () => {
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfa-2a']))).toBe(true);
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfa-2u']))).toBe(false);
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfua-1']))).toBe(true);
    expect(pdfAAllowsAttachments(pdfConformanceTargets(['pdfa-3b']).pdfa)).toBe(true);
    expect(pdfAAllowsAttachments(pdfConformanceTargets(['pdfa-4f']).pdfa)).toBe(true);
    expect(pdfAAllowsAttachments(pdfConformanceTargets(['pdfa-4']).pdfa)).toBe(false);
    expect(pdfAAllowsAttachments(pdfConformanceTargets(['pdfa-2b']).pdfa)).toBe(false);
    // #1994: part 1 is tagged at level a and takes no embedded file.
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfa-1a']))).toBe(true);
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfa-1b']))).toBe(false);
    expect(pdfAAllowsAttachments(pdfConformanceTargets(['pdfa-1b']).pdfa)).toBe(false);
  });

  it('names the combinations no file meets, and settles them', () => {
    expect(pdfConformanceIssues({ conformance: ['pdfa-2b', 'pdfa-3b'] }, 'none')).toEqual([{ problem: 'twoPdfA', value: 'pdfa-3b' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-4', 'pdfua-1'] }, 'none')).toEqual([{ problem: 'pdfA4WithUa1', value: 'pdfa-4' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-4f'] }, 'pdfx4')).toEqual([{ problem: 'pdfA4WithPdfX', value: 'pdfa-4f' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-2a'], accessible: false }, 'none')).toEqual([{ problem: 'untagged', value: 'pdfa-2a' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-2u'], archive: { attach: ['source'] } }, 'none')).toEqual([{ problem: 'attachNotAllowed', value: 'source' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-1b'], archive: { attach: ['config'] } }, 'none')).toEqual([{ problem: 'attachNotAllowed', value: 'config' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-1a'], accessible: false }, 'none')).toEqual([{ problem: 'untagged', value: 'pdfa-1a' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-1b', 'pdfua-1'] }, 'pdfx4')).toEqual([]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-9' as never] }, 'none')).toEqual([{ problem: 'unknown', value: 'pdfa-9' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-2b', 'pdfua-1'] }, 'pdfx4')).toEqual([]);
    expect(settledConformance({ conformance: ['pdfa-4', 'pdfua-1'] }, 'none')).toEqual({ pdfua: true });
    expect(settledConformance({ conformance: ['pdfa-2b', 'pdfua-1'] }, 'pdfx4').pdfa?.id).toBe('pdfa-2b');
  });

  it('reads PDF/UA-2 (#1995): with PDF/A-4 or alone, and back to PDF/UA-1 on an earlier PDF version', () => {
    expect(pdfConformanceTargets(['pdfa-4', 'pdfua-2'])).toEqual({ pdfa: { id: 'pdfa-4', part: 4, level: '' }, pdfua: true, pdfua2: true });
    expect(conformanceNeedsTags(pdfConformanceTargets(['pdfua-2']))).toBe(true);
    expect(pdfConformanceIssues({ conformance: ['pdfa-4', 'pdfua-2'] }, 'none')).toEqual([]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-4f', 'pdfua-2'] }, undefined)).toEqual([]);
    expect(pdfConformanceIssues({ conformance: ['pdfua-2'] }, 'none')).toEqual([]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-2u', 'pdfua-2'] }, 'none')).toEqual([{ problem: 'pdfUa2WithEarlierPdfA', value: 'pdfua-2' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-1a', 'pdfua-2'] }, 'none')).toEqual([{ problem: 'pdfUa2WithEarlierPdfA', value: 'pdfua-2' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfua-2'] }, 'pdfx4')).toEqual([{ problem: 'pdfUa2WithPdfX', value: 'pdfua-2' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfa-4', 'pdfua-1', 'pdfua-2'] }, 'none')).toEqual([{ problem: 'twoPdfUa', value: 'pdfua-1' }]);
    expect(pdfConformanceIssues({ conformance: ['pdfua-2'], accessible: false }, 'none')).toEqual([{ problem: 'untagged', value: 'pdfua-2' }]);
    expect(settledConformance({ conformance: ['pdfa-4', 'pdfua-2'] }, 'none')).toEqual({ pdfa: { id: 'pdfa-4', part: 4, level: '' }, pdfua: true, pdfua2: true });
    expect(settledConformance({ conformance: ['pdfa-3a', 'pdfua-2'] }, 'none')).toEqual({ pdfa: { id: 'pdfa-3a', part: 3, level: 'a' }, pdfua: true });
    expect(settledConformance({ conformance: ['pdfa-4', 'pdfua-2'] }, 'pdfx4')).toEqual({ pdfua: true });
    expect(settledConformance({ conformance: ['pdfa-4', 'pdfua-1', 'pdfua-2'] }, 'none').pdfua2).toBe(true);
  });

  it('resolves and strips the settings', () => {
    expect(resolvePdfGenerationConfig({}).conformance).toEqual([]);
    expect(resolvePdfGenerationConfig({}).archive).toEqual({ onConflict: 'fix', attach: [] });
    expect(resolvePdfGenerationConfig({ archive: { attach: ['source', 'source', 'data'] } }).archive.attach).toEqual(['source', 'data']);
    expect(stripPdfGenerationDefaults({ conformance: [], archive: { onConflict: 'fix', attach: [] } })).toBeUndefined();
    expect(stripPdfGenerationDefaults({ conformance: ['pdfa-3u'], archive: { onConflict: 'error', attach: ['config'] } }))
      .toEqual({ conformance: ['pdfa-3u'], archive: { onConflict: 'error', attach: ['config'] } });
  });

  it('reports a conflict as a config warning', () => {
    const warnings = collectConfigWarnings({ pdfGeneration: { conformance: ['pdfa-4', 'pdfua-1'] } }).filter((w) => w.kind === 'pdfConformanceConflict');
    expect(warnings).toEqual([{ kind: 'pdfConformanceConflict', path: 'pdfGeneration.conformance', value: 'pdfa-4', used: 'pdfua-1', suggestion: 'pdfA4WithUa1' }]);
  });
});
