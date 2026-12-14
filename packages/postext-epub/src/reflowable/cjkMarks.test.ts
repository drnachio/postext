import { describe, expect, it } from 'vitest';
import { buildReflowablePublication } from './index.js';
import { buildBundle } from 'postext';
import type { PostextConfig } from 'postext';
import '../__tests__/sampleBook.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });

async function buildSample(markdown: string, config: PostextConfig = {}) {
  const docs = buildBundle({
    chapters: [{ markdown }],
    config: {
      locale: 'zh-Hant',
      layout: { writingMode: 'vertical-rl' },
      page: { width: pt(360), height: pt(480), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
      bodyText: { fontFamily: 'Noto Serif TC', fontSize: pt(10.5), lineHeight: pt(18) },
      ...config,
    },
  });
  const pub = await buildReflowablePublication(docs, {
    layout: 'reflowable',
    metadata: { title: '史記選讀', language: 'zh-Hant', modified: new Date(Date.UTC(2026, 11, 14)) },
  });
  const css = pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
  const xhtml = pub.items.filter((i) => i.mediaType === 'application/xhtml+xml').map((i) => String(i.data)).join('\n');
  return { css, xhtml };
}

describe('CJK proper-name, book-title and emphasis marks in reflowable EPUB (#2126)', () => {
  it('places proper-name and book-title lines under/left and honours cjk.annotationColor', async () => {
    const { css, xhtml } = await buildSample(
      '# 史記選讀\n\n:name[東漢]:name[班固]:book[漢書]:book[陳勝項籍傳]與:dots[萬人敵]。\n',
      { cjk: { bookTitleMark: 'wavy', annotationColor: { hex: '#b5412c', model: 'hex' } } },
    );
    expect(css).toMatch(/\.pt-dots \{[^}]*text-emphasis: filled dot;[^}]*text-emphasis-color: #b5412c;[^}]*-epub-text-emphasis-color: #b5412c;[^}]*-webkit-text-emphasis-color: #b5412c;/);
    expect(css).toMatch(/\.pt-proper \{[^}]*text-decoration: underline;[^}]*text-decoration-skip-ink: none;[^}]*text-underline-position: under left;[^}]*text-decoration-color: #b5412c;/);
    expect(css).toMatch(/\.pt-book \{[^}]*text-decoration: underline wavy;[^}]*text-decoration-skip-ink: none;[^}]*text-underline-position: under left;[^}]*text-decoration-color: #b5412c;/);
    expect(css).toMatch(/\.pt-side \{[^}]*text-underline-position: under left;[^}]*text-decoration-color: #b5412c;/);
    expect(css).toContain('.pt-proper + .pt-proper, .pt-book + .pt-book {\n  margin-inline-start: 0.1em;\n}');
    expect(xhtml).toContain('<span class="pt-proper">東漢</span><span class="pt-proper">班固</span>');
    expect(xhtml).toContain('<span class="pt-book">漢書</span><span class="pt-book">陳勝項籍傳</span>');
    expect(xhtml).toContain('<span class="pt-dots">萬人敵</span>');
  });

  it('omits mark colour overrides when cjk.annotationColor is unset', async () => {
    const { css } = await buildSample('# 史記\n\n:name[司馬遷]:book[史記]。\n', { cjk: { bookTitleMark: 'wavy' } });
    expect(css).not.toContain('text-emphasis-color');
    expect(css).not.toContain('text-decoration-color');
    expect(css).toMatch(/\.pt-proper \{[^}]*text-underline-position: under left;/);
    expect(css).toMatch(/\.pt-book \{[^}]*text-underline-position: under left;/);
  });
});
