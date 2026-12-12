import { describe, expect, it } from 'vitest';
import { glossaryFromCsv, parseCsv } from './importCsv.js';
import { glossaryFromLatex, latexToMarkdown } from './importLatex.js';
import { glossaryFileFormat, parseGlossaryFile } from './useMarkup.js';

// Glossary files (#1990): a CSV with a header row, a LaTeX glossaries file.

describe('a CSV file', () => {
  it('reads quoted cells, any separator and the usual header names', () => {
    expect(parseCsv('a,"b, c","say ""hi"""\r\n\n1,2,3')).toEqual([['a', 'b, c', 'say "hi"'], ['1', '2', '3']]);
    expect(parseCsv('a;b\n1;2')).toEqual([['a', 'b'], ['1', '2']]);
    const csv = [
      'ID;Kind;Name;Plural;Abbreviation;Expansion;Definition;See also;Notes',
      'pdfua;acronym;;;PDF/UA;PDF for Universal Accessibility;"The ISO standard; tagged";;x',
      ';;kerning;kernings;;;Space between letters;tracking, spacing;',
      ';;;;;;nothing to name it by;;',
    ].join('\n');
    const r = glossaryFromCsv(csv);
    expect(r.entries).toEqual([
      { id: 'pdfua', kind: 'acronym', short: 'PDF/UA', long: 'PDF for Universal Accessibility', description: 'The ISO standard; tagged' },
      { id: 'kerning', term: 'kerning', plural: 'kernings', description: 'Space between letters', seeAlso: ['tracking', 'spacing'] },
    ]);
    expect(r.ignoredColumns).toEqual(['Notes']);
    expect(r.rowsWithoutId).toEqual([4]);
  });

  it('takes a kind by its other names', () => {
    expect(glossaryFromCsv('id,type,short,long\nnato,Abbreviation,NATO,North Atlantic Treaty Organization').entries[0]!.kind).toBe('acronym');
  });
});

describe('a LaTeX glossaries file', () => {
  const TEX = String.raw`
% A comment with \newglossaryentry{ignored}{name=x}
\newglossaryentry{matrix}{
  name=matrix,
  plural=matrices,
  description={A rectangular array of numbers, written $A = (a_{ij})$, see \gls{vector}},
  see=[see also]{vector,tensor}
}
\newglossaryentry{lambda}{name={$\lambda$}, description={Wavelength}, sort=lambda, type=symbols}
\newacronym[description={The standard for accessible PDF},longplural={PDFs for Universal Accessibility}]{pdfua}{PDF/UA}{PDF for Universal Accessibility}
\newabbreviation{html}{HTML}{HyperText Markup Language}
\longnewglossaryentry{caf}{name={caf\'e}}{A place for \emph{coffee} -- and talk~here. 100\%}
\newdualentry{dual}{D}{Dual}{A dual entry}
`;

  it('reads entries, abbreviations, plurals and braces in a description', () => {
    const r = glossaryFromLatex(TEX);
    expect(r.entries).toEqual([
      { id: 'matrix', term: 'matrix', plural: 'matrices', description: 'A rectangular array of numbers, written $A = (a_{ij})$, see :gls{vector}', seeAlso: ['vector', 'tensor'] },
      { id: 'lambda', kind: 'symbol', symbol: '$\\lambda$', description: 'Wavelength', sort: 'lambda' },
      { id: 'pdfua', short: 'PDF/UA', long: 'PDF for Universal Accessibility', longPlural: 'PDFs for Universal Accessibility', description: 'The standard for accessible PDF' },
      { id: 'html', short: 'HTML', long: 'HyperText Markup Language' },
      { id: 'caf', term: 'café', description: 'A place for *coffee* – and talk here. 100%' },
    ]);
    expect(r.skipped).toEqual(['\\newdualentry{dual}']);
  });

  it('turns LaTeX into inline Markdown', () => {
    expect(latexToMarkdown(String.raw`\textbf{bold} \texttt{x_y} \acrshort{pdf} \(x^2\) \ensuremath{\mu} \"{u}ber`)).toBe('**bold** `x_y` :gls{pdf short} $x^2$ $\\mu$ über');
  });
});

describe('a glossary file', () => {
  it('is told apart by its name or its commands', () => {
    expect(glossaryFileFormat('id,term', 'terms.csv')).toBe('csv');
    expect(glossaryFileFormat('\\newacronym{a}{A}{Aa}')).toBe('latex');
    expect(glossaryFileFormat('anything', 'glossary.tex')).toBe('latex');
    expect(parseGlossaryFile('\\newacronym{a}{A}{Aa}').entries).toEqual([{ id: 'a', short: 'A', long: 'Aa' }]);
  });
});
