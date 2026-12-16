import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import { baseConfig, layOut } from './__tests__/vdt.js';
import { checkXml } from './__tests__/xml.js';
import { bookStylesheet, type CssRule } from './css.js';
import { buildReflowablePublication } from './index.js';

const hex = (h: string) => ({ hex: h, model: 'hex' as const });
const em = (value: number) => ({ value, unit: 'em' as const });

const studyConfig: PostextConfig = {
  ...baseConfig,
  markStyles: [
    { id: 'term', name: 'Key term', background: hex('#cce8c8'), color: hex('#1f1c19'), paddingX: em(0.12), paddingTop: em(0.04), paddingBottom: em(0.1) },
    { id: 'date', name: 'Date', background: hex('#fbe0a1'), color: hex('#1f1c19'), borderRadius: em(0.2), decorationBreak: 'clone' },
    { id: 'name', name: 'Name', background: hex('#cfe0f4'), opacity: 60 },
    { id: 'note', name: 'Note', backgroundEnabled: false, line: { position: 'under', style: 'wavy', color: hex('#8a3220'), thickness: em(0.08) } },
  ],
};

const decls = (rules: CssRule[], selector: string): readonly string[] => rules.find((r) => r.selector === selector)?.decls ?? [];

describe('highlight marks (:mark[…]) in reflowable EPUB (#2273)', () => {
  it('emits CSS rules for default and named markStyles', () => {
    const doc = layOut('Text.', studyConfig);
    const rules = bookStylesheet(doc.config, '', { vertical: false }).rules;

    expect(decls(rules, 'mark.pt-mk')).toEqual(expect.arrayContaining([
      'background-color: #cce8c8',
      'color: #1f1c19',
      'border-radius: 0',
      'padding: 0.04em 0.12em 0.1em',
      'box-decoration-break: slice',
      'text-decoration: none',
    ]));
    expect(decls(rules, 'mark.pt-mk-date')).toEqual(expect.arrayContaining([
      'background-color: #fbe0a1',
      'border-radius: 0.2em',
      'box-decoration-break: clone',
      '-webkit-box-decoration-break: clone',
    ]));
    expect(decls(rules, 'mark.pt-mk-name')).toEqual(expect.arrayContaining([
      'background-color: rgba(207, 224, 244, 0.6)',
      'color: inherit',
    ]));
    expect(decls(rules, 'mark.pt-mk-note')).toEqual(expect.arrayContaining([
      'background-color: transparent',
      'text-decoration-line: underline',
      'text-decoration-style: wavy',
      'text-decoration-color: #8a3220',
      'text-decoration-thickness: 0.08em',
    ]));
  });

  it('renders semantic <mark> elements preserving spaces, punctuation, adjacent marks, bold, and character-style marks', async () => {
    const md = [
      '# Study Highlights',
      '',
      'Around :mark[1450]{style="date"} :mark[Johannes Gutenberg]{style="name"} ran a press in :mark[Mainz]{style="name"}, casting :mark[movable type]{style="term"}.',
      '',
      'A bare :mark[default highlight] and a **:mark[movable type]{style="term"}** entry and a :span[styled note]{style="emph"}.',
    ].join('\n');
    const doc = layOut(md, {
      ...studyConfig,
      characterStyles: [{ id: 'emph', italic: true, mark: 'note' }],
    });
    const pub = await buildReflowablePublication([doc], {
      layout: 'reflowable',
      metadata: { title: 'Highlights', language: 'en', modified: new Date(Date.UTC(2026, 10, 10)) },
    });
    const xhtml = pub.items.find((i) => i.href === 'text/chapter-001.xhtml')!.data as string;
    expect(checkXml(xhtml).errors).toEqual([]);

    // Multi-word marks stay a single <mark>; adjacent marks stay separate.
    expect(xhtml).toContain('<mark class="pt-mk pt-mk-date">1450</mark> <mark class="pt-mk pt-mk-name">Johannes Gutenberg</mark>');
    // Glued trailing punctuation stays outside <mark>.
    expect(xhtml).toContain('<mark class="pt-mk pt-mk-name">Mainz</mark>,');
    expect(xhtml).toContain('<mark class="pt-mk pt-mk-term">movable type</mark>.');
    // Bare :mark[…] uses mark.pt-mk (fallback to first style).
    expect(xhtml).toContain('<mark class="pt-mk">default highlight</mark>');
    // Multi-word bold inside a mark stays one <mark><strong>…</strong></mark>.
    expect(xhtml).toContain('<mark class="pt-mk pt-mk-term"><strong>movable type</strong></mark>');
    // Character style with mark property renders <mark> around the character style span.
    expect(xhtml).toContain('<mark class="pt-mk pt-mk-note"><span class="pt-cs-emph">styled note</span></mark>');
  });
});
