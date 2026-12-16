import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { baseConfig, layOut, pt } from './__tests__/vdt.js';
import { buildReflowablePublication } from './index.js';

// #1059: a box style's corners of their own and border per side reflow as
// CSS; a joined tab reflows as a plain tab.

const hex = (h: string) => ({ hex: h, model: 'hex' as const });

async function css(config: PostextConfig): Promise<string> {
  const pub = await buildReflowablePublication([layOut(':::callout{type="card" label="Words"}\nInside.\n:::', config)], {
    layout: 'reflowable',
    metadata: { title: 'Sample book', language: 'en-US', modified: new Date(Date.UTC(2026, 9, 20)) },
    resourceBytes: () => undefined,
  });
  return pub.items.filter((i) => i.mediaType === 'text/css').map((i) => String(i.data)).join('\n');
}
const rule = (sheet: string) => /aside\.pt-callout-card \{[^}]*\}/.exec(sheet)?.[0] ?? '';

describe('box shapes in the reflowable EPUB (#1059)', () => {
  it('writes a radius per corner and a border on the top only', async () => {
    const sheet = await css({
      ...baseConfig,
      calloutStyles: [{
        id: 'card',
        borderRadius: { topLeft: pt(6), bottomRight: pt(6) },
        border: { enabled: false, color: hex('#aa0000'), width: pt(1.5), sides: { top: { enabled: true } } },
        label: { joined: true },
      }],
    });
    const r = rule(sheet);
    expect(r).toMatch(/border-radius: [\d.]+em 0 [\d.]+em 0/);
    expect(r).toMatch(/border-top: 2px solid #aa0000/);
    expect(r).toContain('border-left: none');
    expect(r).not.toMatch(/border: /);
  });

  it('keeps one radius and one border as before', async () => {
    const r = rule(await css({ ...baseConfig, calloutStyles: [{ id: 'card', borderRadius: pt(6), border: { enabled: true, color: hex('#000000'), width: pt(1.5) } }] }));
    expect(r).toMatch(/border: 2px solid #000000/);
    expect(r).toMatch(/border-radius: [\d.]+em;/);
  });

  it('emits bold and italic body colors for dark-background callouts (#2080)', async () => {
    const sheet = await css({
      ...baseConfig,
      bodyText: { ...baseConfig.bodyText, color: hex('#1f2124'), boldColor: hex('#1f2124'), italicColor: hex('#1f2124') },
      calloutStyles: [{
        id: 'card',
        background: hex('#1f2124'),
        body: { color: hex('#ffffff'), boldColor: hex('#ffffff'), italicColor: hex('#ffe066') },
      }],
    });
    expect(sheet).toMatch(/aside\.pt-callout-card strong, aside\.pt-callout-card b \{\n {2}color: #ffffff;\n\}/);
    expect(sheet).toMatch(/aside\.pt-callout-card em, aside\.pt-callout-card i \{\n {2}color: #ffe066;\n\}/);
  });

  it('styles .pt-callout-title from label tab pill instead of default titleStyle (#2248)', async () => {
    const sheet = await css({
      ...baseConfig,
      calloutStyles: [{
        id: 'card',
        backgroundEnabled: true,
        background: hex('#ffffff'),
        label: {
          position: 'top-left',
          background: hex('#2f4f7a'),
          color: hex('#ffffff'),
          fontWeight: 700,
          paddingX: pt(6),
        },
      }],
    });
    expect(sheet).toMatch(/aside\.pt-callout-card > \.pt-callout-title \{[^}]*color: #ffffff;[^}]*display: inline-block;[^}]*background-color: #2f4f7a;/);
  });

  it('renders setsContent design callouts as responsive inline SVGs with packaged images (#2252)', async () => {
    const svgBytes = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 40"><path d="M0 20H100" stroke="#7f9ccc"/></svg>');
    const doc = layOut(':::callout{type="practice" title="Trace and write"}\ndog\n:::', {
      ...baseConfig,
      resourceTypes: [{ id: 'ruling', name: 'Ruling', shortLabel: '', captionPrefix: '', numberingTemplate: '', resetOn: 'never', counterFormat: 'decimal', defaultPlacement: { position: 'here' } }],
      calloutStyles: [{
        id: 'practice',
        backgroundEnabled: false,
        design: {
          setsContent: true,
          minHeight: pt(60),
          slot: {
            elements: [
              { kind: 'image', id: 'lines', resourceId: 'ruling-1', decorative: true, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(0) }, size: { width: pt(200), height: pt(60) } } },
              { kind: 'text', id: 'model', content: '{boxText}', fontSize: pt(18), color: hex('#22304a'), align: 'left', placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(10) } } },
              { kind: 'text', id: 'copies', content: '{boxText}', fontSize: pt(18), color: hex('#4d5b76'), align: 'left', dotted: {}, repeat: { gap: pt(10) }, placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(0), y: pt(30) }, size: { width: 'fill' } } },
            ],
          },
        },
      }],
    }, [{
      id: 'ruling-1', typeId: 'ruling', kind: 'svg', createdAt: 0, updatedAt: 0,
      svg: { fileId: 'ruling-1.svg', width: 200, height: 60 },
    }]);
    const pub = await buildReflowablePublication([doc], {
      layout: 'reflowable',
      metadata: { title: 'Workbook', language: 'en-US', modified: new Date(Date.UTC(2026, 11, 16)) },
      resourceBytes: (id) => (id === 'ruling-1.svg' ? { bytes: svgBytes, mediaType: 'image/svg+xml' } : undefined),
    });
    const xhtml = pub.items.filter((i) => i.mediaType === 'application/xhtml+xml' && i.href.includes('chapter')).map((i) => String(i.data)).join('\n');
    expect(xhtml).toContain('class="pt-callout pt-callout-practice pt-callout-drawn"');
    expect(xhtml).toContain('class="pt-callout-drawing"');
    expect(xhtml).toContain('<image href="../images/');
    expect(xhtml).toContain('>dog</text>');
    expect(xhtml).not.toContain('<p class="pt-callout-title">dog dog');
    expect(pub.items.some((i) => i.href.startsWith('images/') && i.mediaType === 'image/svg+xml')).toBe(true);
  });

  it('rotates turned callouts 180deg and inherits callout body for inheritsBody paragraph styles (#2267)', async () => {
    const doc = layOut(':::exercise\nPick one.\n\n- [x] Octopus\n- [ ] Crab\n:::', {
      ...baseConfig,
      bodyText: { fontFamily: 'Nunito', fontSize: pt(10.5), lineHeight: pt(15), color: hex('#16324a') },
      calloutStyles: [{
        id: 'turned',
        title: '',
        backgroundEnabled: false,
        border: { enabled: false },
        body: { fontFamily: 'Fredoka', fontSize: pt(8.5), lineHeight: pt(11), color: hex('#5d7180') },
      }],
      exerciseStyles: [{
        id: 'puzzle',
        solutions: { placement: 'inverted', box: 'turned' },
      }],
    });
    const pub = await buildReflowablePublication([doc], {
      layout: 'reflowable',
      metadata: { title: 'Puzzles', language: 'en-GB', modified: new Date(Date.UTC(2026, 11, 16)) },
    });
    const xhtml = pub.items.filter((i) => i.mediaType === 'application/xhtml+xml' && i.href.includes('chapter')).map((i) => String(i.data)).join('\n');
    const css = String(pub.items.find((i) => i.href === 'styles/book.css')?.data ?? '');
    expect(xhtml).toContain('<aside class="pt-callout pt-callout-turned pt-turned">');
    expect(css).toContain('aside.pt-turned {\n  transform: rotate(180deg);\n}');
    expect(css).toMatch(/aside\.pt-callout-turned p\.ps-__postext-ex-puzzle-key \{[^}]*font-family: "Fredoka"[^}]*color: #5d7180;[^}]*font-size: 1em;[^}]*line-height: 1\.294;/);
  });
});
