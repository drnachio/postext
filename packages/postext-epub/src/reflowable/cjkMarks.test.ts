import { describe, expect, it } from 'vitest';
import { buildReflowablePublication } from './index.js';
import { appendLine, type InlineContext, type TextSink } from './inline.js';
import { buildBundle } from 'postext';
import type { PostextConfig, VDTLine } from 'postext';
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

  it('honours cjk.warichu colour, vertical callout block-axis margins, and CJK paragraph indents (#2127)', async () => {
    const { css } = await buildSample(
      '# 第一回\n\n:::callout{type="meipi" span="side"}\n妙！\n:::\n\n列位看官：:warichu[自占地步。]\n',
      {
        bodyText: { fontFamily: 'Noto Serif TC', fontSize: pt(12), lineHeight: pt(21), firstLineIndent: { value: 2, unit: 'em' }, indentAfterHeading: true },
        cjk: { warichu: { color: { hex: '#b0362a', model: 'hex' } } },
        calloutStyles: [{
          id: 'meipi',
          marginTop: pt(9),
          marginBottom: pt(0),
          padding: { top: pt(6), right: pt(0), bottom: pt(3), left: pt(12) },
          body: { fontFamily: 'LXGW WenKai TC', fontSize: pt(7), lineHeight: pt(10), color: { hex: '#b0362a', model: 'hex' } },
        }],
      },
    );
    expect(css).toContain('.pt-warichu {\n  font-size: 0.6em;\n  color: #b0362a;\n}');
    expect(css).toMatch(/aside\.pt-callout \{\n  margin: 0 1em;\n  padding: 1em 0\.75em;/);
    expect(css).toMatch(/aside\.pt-callout-meipi \{[^}]*padding: 1em 0\.5em 0em 0\.25em;\n  margin: 0 0\.75em 0 0em;/);
    expect(css).not.toContain('aside + p');
  });

  it('scales zhuyin ruby, aligns centred-callout titles to start, sets list label font, and bounds vertical figures (#2129)', async () => {
    const { css, xhtml } = await buildSample(
      '# {寓言兩則|ㄩˋ|ㄧㄢˊ|ㄌㄧㄤˇ|ㄗㄜˊ}\n\n1. {守株|ㄕㄡˇ|ㄓㄨ}\n\n:::callout{type="chars" span="side"}\n{株|ㄓㄨ}\n:::\n',
      {
        bodyText: { fontFamily: 'Iansui', fontSize: pt(16), lineHeight: pt(32) },
        cjk: { ruby: { fontFamily: 'LXGW WenKai TC', fontSize: { value: 0.5, unit: 'em' } } },
        orderedLists: { numberFormat: 'trad-chinese-informal', separator: '、', fontFamily: 'Noto Sans TC', fontWeight: 700, color: { hex: '#b83f28', model: 'hex' } },
        calloutStyles: [{
          id: 'chars',
          title: '生字',
          body: { fontFamily: 'Iansui', fontSize: pt(22), lineHeight: pt(40), textAlign: 'center' as never },
        }],
      },
    );
    expect(xhtml).toContain('<ruby class="pt-ruby-zhuyin">兩<rt>ㄌㄧㄤˇ</rt></ruby>');
    expect(css).toContain('ruby.pt-ruby-zhuyin rt {\n  font-size: 0.3em;\n  line-height: 1;\n}');
    expect(css).toMatch(/aside\.pt-callout-chars > \.pt-callout-title \{[^}]*text-align: start;/);
    expect(css).toMatch(/ol > li > \.pt-lbl:first-child \{[^}]*font-family: "Noto Sans TC", sans-serif;/);
    expect(css).toMatch(/figure img \{[^}]*max-height: calc\(100vh - 2em\);[^}]*max-width: calc\(100vw - 2em\);/);
  });

  it('honours heading level and headingStyle firstLineIndent in body ems (#2132)', async () => {
    const { css } = await buildSample(
      '# 通知\n\n## 培训时间\n\n### 排版规范\n\n# 附件 {style="annex"}\n\n正文。\n',
      {
        locale: 'zh-Hans',
        layout: { writingMode: 'horizontal-tb' },
        bodyText: { fontFamily: 'Noto Serif SC', fontSize: pt(15.75), lineHeight: pt(29) },
        headings: {
          levels: [
            { level: 1, fontSize: pt(22), fontWeight: 900 },
            { level: 2, fontSize: pt(15.75), lineHeight: pt(29), firstLineIndent: { value: 2, unit: 'em' } },
            { level: 3, fontSize: pt(31.5), lineHeight: pt(36), firstLineIndent: { value: 2, unit: 'em' } },
          ],
        },
        headingStyles: [
          { id: 'annex', firstLineIndent: pt(0) },
          { id: 'indented', firstLineIndent: { value: 2, unit: 'em' } },
        ],
      },
    );
    expect(css).toMatch(/h2 \{[^}]*text-indent: 2em;/);
    expect(css).toMatch(/h3 \{[^}]*text-indent: 1em;/);
    expect(css).toMatch(/\.hs-annex \{[^}]*text-indent: 0;/);
    expect(css).toMatch(/\.hs-indented \{[^}]*text-indent: 2rem;/);
  });

  it('preserves a source space consumed at a CJK/Latin line break without adding one to unspaced CJK (#2133)', () => {
    const ctx: InlineContext = { doc: 0, lang: 'zh-Hant', basePx: 14, noteRef: () => true };
    const mkLine = (text: string, plainStart: number, plainEnd: number): VDTLine => ({
      text,
      bbox: { x: 0, y: 0, width: 100, height: 12 },
      baseline: 10,
      hyphenated: false,
      plainStart,
      plainEnd,
    });
    const spaced: TextSink = { inl: [] };
    appendLine(spaced, mkLine('read 山月', 0, 7), ctx);
    appendLine(spaced, mkLine('here', 8, 12), ctx);
    expect(spaced.inl.map((i) => (i.t === 'text' ? i.text : '')).join('')).toBe('read 山月 here');

    const unspaced: TextSink = { inl: [] };
    appendLine(unspaced, mkLine('明月光', 0, 3), ctx);
    appendLine(unspaced, mkLine('疑是', 3, 5), ctx);
    expect(unspaced.inl.map((i) => (i.t === 'text' ? i.text : '')).join('')).toBe('明月光疑是');
  });

  it('restores heading margins for headingStyles with advancedDesign when base level zeroed margins (#2133)', async () => {
    const { css } = await buildSample(
      '# Night Thoughts {style="en"}\n\nVerse.\n\n# 靜夜思 {style="zh"}\n\n牀前明月光。\n',
      {
        locale: 'zh-Hant',
        layout: { writingMode: 'horizontal-tb' },
        headings: {
          fontFamily: 'Noto Serif TC',
          fontWeight: 400,
          levels: [{ level: 1, marginTop: pt(0), marginBottom: pt(0) }],
        },
        headingStyles: [
          { id: 'en', fontFamily: 'Source Serif 4', italic: true, advancedDesign: { enabled: true, slot: { elements: [] } } },
          { id: 'zh', fontWeight: 700, advancedDesign: { enabled: true, slot: { elements: [] } } },
        ],
      },
    );
    expect(css).toMatch(/\.hs-en \{[^}]*margin: 1\.5em 0 0\.5em;/);
    expect(css).toMatch(/\.hs-zh \{[^}]*margin: 1\.5em 0 0\.5em;/);
  });
});
