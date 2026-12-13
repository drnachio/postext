// The PDF/A and PDF/UA settings (#1962): what a choice writes, what cannot
// combine, and the attachments an archive copy carries.

import { createElement as h } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { SandboxStoreContext } from '../../../context/SandboxContext.js';
import { DEFAULT_LABELS } from '../../../types/defaultLabels.js';
import { PdfGenerationSection } from './PdfGenerationSection.js';
import { conformanceList, formulaMathMLOptions, pdfA4Blocker, pdfUa2Blocker, toggledAttachment, withConformance, withFormulaMathML } from './PdfConformanceFields.js';

function render(config: PostextConfig): string {
  const state = { config, resources: [], labels: DEFAULT_LABELS, locale: 'en', chapters: [], activeChapterId: null, markdown: '', selection: null };
  const store = { getSnapshot: () => state, subscribe: () => () => {}, dispatch: () => {} };
  return renderToString(h(SandboxStoreContext, { value: store as never }, h(PdfGenerationSection)));
}

describe('conformanceList', () => {
  it('puts the PDF/A target first and PDF/UA-1 after it', () => {
    expect(conformanceList('pdfa-2u', true)).toEqual(['pdfa-2u', 'pdfua-1']);
    expect(conformanceList('none', true)).toEqual(['pdfua-1']);
    expect(conformanceList('none', false)).toEqual([]);
    expect(conformanceList('pdfa-9', false)).toEqual([]);
    // #1995: PDF/UA-2.
    expect(conformanceList('pdfa-4', 2)).toEqual(['pdfa-4', 'pdfua-2']);
    expect(conformanceList('none', 1)).toEqual(['pdfua-1']);
  });
});

describe('pdfUa2Blocker', () => {
  it('names what PDF/UA-2 cannot combine with', () => {
    expect(pdfUa2Blocker(2, undefined)).toBe('pdfa');
    expect(pdfUa2Blocker(undefined, 'pdfx4')).toBe('pdfx');
    expect(pdfUa2Blocker(4, 'none')).toBeUndefined();
    expect(pdfUa2Blocker(undefined, undefined)).toBeUndefined();
  });
});

describe('pdfA4Blocker', () => {
  it('names what PDF/A-4 cannot combine with', () => {
    expect(pdfA4Blocker(true, 'pdfx4')).toBe('ua');
    expect(pdfA4Blocker(false, 'pdfx1a')).toBe('pdfx');
    expect(pdfA4Blocker(false, 'none')).toBeUndefined();
    expect(pdfA4Blocker(false, undefined)).toBeUndefined();
  });
});

describe('withConformance', () => {
  it('writes the targets and the archive without their defaults, keeping the other settings', () => {
    expect(withConformance({ outlines: false }, ['pdfa-3b'], { onConflict: 'fix', attach: ['source'] }))
      .toEqual({ outlines: false, conformance: ['pdfa-3b'], archive: { attach: ['source'] } });
  });
  it('drops an empty list and a default archive, and leaves nothing when nothing is set', () => {
    expect(withConformance({ conformance: ['pdfa-2b'], archive: { onConflict: 'error' } }, [], { onConflict: 'fix', attach: [] })).toBeUndefined();
    expect(withConformance({ accessible: false, conformance: ['pdfua-1'] }, [], undefined)).toEqual({ accessible: false });
  });
});

describe('toggledAttachment', () => {
  it('adds and removes a kind, in the order the settings list them', () => {
    expect(toggledAttachment(['data'], 'source', true)).toEqual(['source', 'data']);
    expect(toggledAttachment(['source', 'config'], 'source', false)).toEqual(['config']);
  });
});

describe('PdfGenerationSection conformance groups', () => {
  it('says why PDF/UA-1 is off limits with PDF/A-4, and why attachments are with part 2', () => {
    const a4 = render({ pdfGeneration: { conformance: ['pdfa-4'] } });
    expect(a4).toContain(DEFAULT_LABELS.pdfConformanceUaWithA4);
    const a2 = render({ pdfGeneration: { conformance: ['pdfa-2b'] } });
    expect(a2).toContain(DEFAULT_LABELS.pdfArchiveAttachHint);
    const a3 = render({ pdfGeneration: { conformance: ['pdfa-3b'] } });
    expect(a3).not.toContain(DEFAULT_LABELS.pdfArchiveAttachHint);
    // #1994: part 1 takes no attachments either, and lists its levels.
    const a1 = render({ pdfGeneration: { conformance: ['pdfa-1b'] } });
    expect(a1).toContain(DEFAULT_LABELS.pdfArchiveAttachHint);
    expect(a1).toContain('PDF/A-1b');
    // #1995: PDF/UA-2 needs PDF 2.0.
    expect(a2).toContain(DEFAULT_LABELS.pdfConformanceUa2Needs20);
    expect(a4).not.toContain(DEFAULT_LABELS.pdfConformanceUa2Needs20);
  });
});

describe('formulaMathML (#1976)', () => {
  it('writes the mode, leaving the default out', () => {
    expect(withFormulaMathML({ conformance: ['pdfua-2'] }, 'structure')).toEqual({ conformance: ['pdfua-2'], formulaMathML: 'structure' });
    expect(withFormulaMathML({ formulaMathML: 'structure' }, 'auto')).toBeUndefined();
    expect(withFormulaMathML(undefined, 'none')).toEqual({ formulaMathML: 'none' });
  });

  it('greys out the modes that write MathML without PDF/UA-2, except the one set', () => {
    const off = formulaMathMLOptions(DEFAULT_LABELS, true, 'structure');
    expect(off.map((o) => [o.value, !!('disabled' in o && o.disabled)])).toEqual([['auto', false], ['associated', true], ['structure', false], ['none', false]]);
    expect(off[1]!.description).toBe(DEFAULT_LABELS.pdfFormulaMathMLNeedsUa2);
    expect(formulaMathMLOptions(DEFAULT_LABELS, false, 'auto').some((o) => 'disabled' in o && o.disabled)).toBe(false);
  });

  it('lists the choice in the PDF settings', () => {
    expect(render({ pdfGeneration: { conformance: ['pdfua-2'] } })).toContain(DEFAULT_LABELS.pdfFormulaMathML);
  });
});
