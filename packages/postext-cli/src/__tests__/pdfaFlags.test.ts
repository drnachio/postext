// `postext pdf --pdfa / --pdfua / --validate` (#1962): the flags set
// pdfGeneration.conformance over the book's, and the veraPDF report reader.
import { describe, expect, it } from 'bun:test';
import { Options, UsageError } from '../args';
import { PDF_OPTIONS } from '../commands';
import { cliConformance } from '../outputs/pdf';
import { failedRules, verapdfFlavours } from '../outputs/validate';

describe('--pdfa and --pdfua', () => {
  it('are listed among the pdf options', () => {
    for (const name of ['pdfa', 'pdfua', 'formula-mathml', 'validate']) expect(PDF_OPTIONS.some((o) => o.name === name)).toBe(true);
  });

  it('leave the book alone when neither is given', () => {
    expect(cliConformance(['pdfa-2b'], new Options({}))).toBeUndefined();
  });

  it('replace the book\'s PDF/A part and add or drop PDF/UA', () => {
    expect(cliConformance(['pdfa-2b', 'pdfua-1'], new Options({ pdfa: '3u' }))).toEqual(['pdfa-3u', 'pdfua-1']);
    expect(cliConformance(['pdfa-2b'], new Options({ pdfua: '1' }))).toEqual(['pdfa-2b', 'pdfua-1']);
    expect(cliConformance(['pdfa-2b', 'pdfua-1'], new Options({ pdfa: 'none', pdfua: 'none' }))).toEqual([]);
    expect(cliConformance(undefined, new Options({ pdfa: 'PDFA-4f' }))).toEqual(['pdfa-4f']);
    // #1994: PDF/A-1.
    expect(cliConformance(['pdfa-2u', 'pdfua-1'], new Options({ pdfa: '1a' }))).toEqual(['pdfa-1a', 'pdfua-1']);
    expect(cliConformance(undefined, new Options({ pdfa: '1b' }))).toEqual(['pdfa-1b']);
    // #1995: PDF/UA-2 in place of PDF/UA-1.
    expect(cliConformance(['pdfa-4', 'pdfua-1'], new Options({ pdfua: '2' }))).toEqual(['pdfa-4', 'pdfua-2']);
    expect(cliConformance(['pdfua-2'], new Options({ pdfua: 'none' }))).toEqual([]);
  });

  it('refuse other values', () => {
    expect(() => cliConformance(undefined, new Options({ pdfa: '1u' }))).toThrow(UsageError);
    expect(() => cliConformance(undefined, new Options({ pdfua: '3' }))).toThrow(UsageError);
  });
});

describe('--validate', () => {
  it('names one veraPDF flavour per target', () => {
    expect(verapdfFlavours({ conformance: ['pdfa-3u', 'pdfua-1'] }, undefined)).toEqual(['3u', 'ua1']);
    expect(verapdfFlavours({ conformance: ['pdfa-4', 'pdfua-1'] }, undefined)).toEqual(['ua1']);
    expect(verapdfFlavours({}, undefined)).toEqual([]);
    expect(verapdfFlavours({ conformance: ['pdfa-1a', 'pdfua-1'] }, undefined)).toEqual(['1a', 'ua1']);
    expect(verapdfFlavours({ conformance: ['pdfa-4', 'pdfua-2'] }, undefined)).toEqual(['4', 'ua2']);
    // PDF/UA-2 on PDF 1.7 is tagged as PDF/UA-1.
    expect(verapdfFlavours({ conformance: ['pdfa-2u', 'pdfua-2'] }, undefined)).toEqual(['2u', 'ua1']);
  });

  it('reads the failed rules of a report', () => {
    const xml = '<rule specification="ISO 19005-2:2011" clause="6.2.11.4.1" testNumber="1" status="failed" failedChecks="3">'
      + '<description>The font &quot;F1&quot; must be embedded</description></rule>'
      + '<rule specification="ISO 19005-2:2011" clause="6.1.3" status="passed"><description>ok</description></rule>';
    expect(failedRules(xml)).toEqual([{ clause: 'ISO 19005-2:2011 6.2.11.4.1', description: 'The font "F1" must be embedded', checks: 3 }]);
  });
});
