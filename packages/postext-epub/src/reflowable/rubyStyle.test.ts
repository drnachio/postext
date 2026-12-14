import { describe, expect, it } from 'vitest';
import { buildReflowablePublication } from './index.js';
import { buildBundle } from 'postext';
import type { PostextConfig } from 'postext';
import '../__tests__/sampleBook.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const em = (value: number) => ({ value, unit: 'em' as const });

async function cssOf(config: PostextConfig): Promise<string> {
  const docs = buildBundle({
    chapters: [{ markdown: '# 第一課\n\n{人之初|rén zhī chū}。\n' }],
    config: {
      locale: 'zh-HK',
      page: { width: pt(360), height: pt(480), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
      bodyText: { fontFamily: 'LXGW WenKai TC', fontSize: pt(26), lineHeight: pt(54) },
      ...config,
    },
  });
  const pub = await buildReflowablePublication(docs, {
    layout: 'reflowable',
    metadata: { title: '蒙學誦讀', language: 'zh-HK', modified: new Date(Date.UTC(2026, 11, 14)) },
  });
  return pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
}

describe('ruby styles in a reflowable book (#2125)', () => {
  it('honours cjk.ruby fontFamily, fontSize and color on rt', async () => {
    const css = await cssOf({
      cjk: {
        ruby: {
          fontFamily: 'Andika',
          fontSize: em(0.38),
          color: { hex: '#355a4d', model: 'hex' },
        },
      },
    });
    expect(css).toContain('rt {\n  font-family: "Andika",');
    expect(css).toContain('font-weight: 400;');
    expect(css).toContain('font-style: normal;');
    expect(css).toContain('font-size: 0.38em;');
    expect(css).toContain('color: #355a4d;');
  });

  it('falls back to cjk.annotationColor when ruby.color is unset and converts pt sizes to em', async () => {
    const css = await cssOf({
      cjk: {
        annotationColor: { hex: '#2f7a5e', model: 'hex' },
        ruby: { fontSize: pt(13) },
      },
    });
    expect(css).toContain('rt {\n  font-size: 0.5em;\n  color: #2f7a5e;\n}');
  });
});
