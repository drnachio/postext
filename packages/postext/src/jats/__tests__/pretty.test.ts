// The XML pretty-printer (#2199): element-only content broken one element
// per line, everything else as written, linear time on unclosed tags.

import { describe, expect, it } from 'vitest';
import { prettyXml } from '../pretty.js';

describe('prettyXml', () => {
  it('indents element-only content and leaves text and mixed content', () => {
    expect(prettyXml('<sec><title>A <italic>b</italic></title><p>c<br/>d</p></sec>')).toBe(
      '<sec>\n  <title>A <italic>b</italic></title>\n  <p>c<br/>d</p>\n</sec>',
    );
  });

  it('keeps attributes, self-closing tags and qualified names', () => {
    expect(prettyXml('<fig id="f1"><graphic xlink:href="a.png"/><caption><p>x</p></caption></fig>')).toBe(
      '<fig id="f1">\n  <graphic xlink:href="a.png"/>\n  <caption>\n    <p>x</p>\n  </caption>\n</fig>',
    );
  });

  it('keeps a stray or unclosed `<` as text', () => {
    expect(prettyXml('<p>a < b</p>')).toBe('<p>a < b</p>');
    expect(prettyXml('<p>x</p><A--')).toBe('<p>x</p><A--');
    expect(prettyXml('<<a>')).toBe('<<a>');
  });

  it('runs in linear time on adversarial input', () => {
    for (const s of [`<A${'-'.repeat(50_000)}`, '<a'.repeat(50_000), `<${'/'.repeat(50_000)}`]) {
      const t = performance.now();
      expect(prettyXml(s)).toBe(s);
      expect(performance.now() - t).toBeLessThan(500);
    }
  });
});
