import { describe, expect, it } from 'vitest';
import { extractFrontmatter } from 'postext';
import { pdfFileName } from './pdfFileName.js';

describe('the PDF download name', () => {
  it('uses the words of the heading without its design or its credits', () => {
    const markdown = [
      ':::numbering{format="decimal" startAt=1}',
      '',
      '# Las bases \\\\ de la bioquímica {style="cap-1" intro="Este primer capítulo…" credit="Ilustración de Ana"}',
      '',
      'Some text.',
    ].join('\n');
    expect(pdfFileName({ markdown, metadata: {} })).toBe('Las-bases-de-la-bioquímica.pdf');
  });

  it('prefers a typed title over a heading and skips blank titles', () => {
    const markdown = '## Contents\n\n# **Leaf** pigments';
    const { metadata } = extractFrontmatter('---\ntitle: 1984\n---\n');
    expect(pdfFileName({ markdown, metadata })).toBe('1984.pdf');
    expect(pdfFileName({ markdown, metadata: { title: '  ' } })).toBe('Leaf-pigments.pdf');
  });

  it('leaves room for an extension on long multilingual titles', () => {
    const markdown = `# ${'本'.repeat(120)}`;
    expect(pdfFileName({ markdown, metadata: {} })).toBe(`${'本'.repeat(66)}.pdf`);
  });

  it('never promotes a following line or a path to the name', () => {
    for (const markdown of ['', '# \nA paragraph', '# ../', '## Only a subheading']) {
      expect(pdfFileName({ markdown, metadata: {} })).toBe('document.pdf');
    }
  });
});
