import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { resolveFootnotesConfig, stripFootnotesDefaults } from '../../defaults/structure/footnotes.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { defaultResourceTypes } from '../../defaults/resources/resourceTypes.js';
import type { PostextConfig, Resource } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';

// #1747: what Russian books, and those of the languages that share their
// tradition, do of their own: notes counted by page, tables labelled on a
// line of their own, dialogue on an em dash.
installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });
const page = { width: pt(400), height: pt(600), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } };
const build = (markdown: string, locale: string, extra: PostextConfig = {}, resources: Resource[] = []): VDTDocument =>
  buildDocument({ markdown, resources }, { locale, page, bodyText: { hyphenation: { enabled: false } }, ...extra });

const table: Resource = {
  id: 'tab', typeId: 'table', kind: 'table', caption: 'Население городов', createdAt: 0, updatedAt: 0,
  table: { model: { headerRowCount: 1, rows: [[{ content: 'Город' }, { content: 'Жители' }], [{ content: 'Омск' }, { content: '1' }]] } },
};
const captionOf = (doc: VDTDocument) => {
  const all = [...doc.blocks, ...doc.pages.flatMap((p) => p.floats ?? [])];
  return all.find((b) => b.type === 'resource')!.resourceBlock!;
};

describe('footnotes', () => {
  it('count by page, with asterisks and a first-line indent', () => {
    for (const locale of ['ru', 'ru-RU', 'uk', 'be', 'kk', 'ky', 'tt', 'ba', 'tg', 'mn']) {
      const f = resolveFootnotesConfig(undefined, locale);
      expect([locale, f.numbering, f.firstLineIndent]).toEqual([locale, 'page', { value: 1.5, unit: 'em' }]);
      expect(resolveFootnotesConfig({ numberFormat: 'symbols' }, locale).symbols).toEqual(['*']);
    }
    for (const locale of ['bg', 'sr', 'mk', 'en', 'kk-Latn']) {
      const f = resolveFootnotesConfig(undefined, locale);
      expect([locale, f.numbering, f.firstLineIndent.value]).toEqual([locale, 'chapter', 0]);
    }
    expect(resolveFootnotesConfig({ placement: 'chapterEnd' }, 'ru').numbering).toBe('chapter');
  });

  it('keep what the config writes, and strip what is the default', () => {
    expect(stripFootnotesDefaults({ numbering: 'page', firstLineIndent: { value: 1.5, unit: 'em' }, symbols: ['*'] }, 'ru')).toBeUndefined();
    expect(stripFootnotesDefaults({ numbering: 'chapter', firstLineIndent: { value: 0, unit: 'em' } }, 'ru')).toEqual({ numbering: 'chapter', firstLineIndent: { value: 0, unit: 'em' } });
    expect(resolveFootnotesConfig({ numberFormat: 'symbols', symbols: ['*', '†', '‡', '§', '‖', '¶'] }, 'ru').symbols).toEqual(['*', '†', '‡', '§', '‖', '¶']);
  });

  it('start again on the second page, the number indented', () => {
    const doc = build(`Слово[^a].\n\n${'Слово за словом. '.repeat(260)}\n\nКонец[^b].\n\n[^a]: Первая сноска.\n\n[^b]: Вторая сноска.`, 'ru');
    const notes = doc.blocks.filter((b) => b.lines.some((l) => l.text.includes('сноска')));
    const starts = notes.map((b) => b.lines[0]!.text.slice(0, 1));
    expect(starts).toEqual(['1', '1']);
    expect(doc.pages.length).toBeGreaterThan(1);
    const line = notes[0]!.lines[0]!;
    expect(line.bbox.x).toBeGreaterThan(notes[0]!.bbox.x);
  });

  it('a mark keeps to the stop after it', () => {
    const doc = build(`${'Слово '.repeat(60)}конец[^a].\n\n[^a]: Сноска.`, 'ru');
    const body = doc.blocks.find((b) => b.type === 'paragraph')!;
    for (const line of body.lines) expect(line.text.startsWith('.')).toBe(false);
  });
});

describe('captions', () => {
  it('a table carries its label on a line of its own, set right over a centred title', () => {
    const { captionLines, ...block } = captionOf(build('# Глава\n\n::resource{id="tab"}', 'ru', {}, [table]));
    expect(captionLines!.map((l) => l.text)).toEqual([`Таблица${String.fromCharCode(0xa0)}1.1`, 'Население городов']);
    const [label, title] = captionLines!;
    const dx = (20 * 300) / 72; // the page margin
    expect(label!.bbox.x + label!.bbox.width).toBeCloseTo(block.bodyRect.x + block.bodyRect.width + dx, 0);
    expect(title!.bbox.x + title!.bbox.width / 2).toBeCloseTo(block.bodyRect.x + block.bodyRect.width / 2 + dx, 0);
    expect(title!.bbox.y - label!.bbox.y).toBeCloseTo(label!.bbox.height, 0);
  });

  it('a label without a description is one line', () => {
    const { captionLines } = captionOf(build('# Глава\n\n::resource{id="tab"}', 'ru', {}, [{ ...table, caption: '' }]));
    expect(captionLines!.length).toBe(1);
  });

  it('figures say Рис., Мал. and Фиг.', () => {
    const prefix = (locale: string) => defaultResourceTypes(locale)[0]!.captionPrefix;
    expect(['ru', 'uk', 'be', 'bg', 'sr'].map(prefix)).toEqual(['Рис.', 'Рис.', 'Мал.', 'Фиг.', 'Слика']);
  });

  it('Serbian, Macedonian and Latin tables keep one line', () => {
    for (const locale of ['sr', 'mk', 'en', 'sr-Latn']) {
      expect(defaultResourceTypes(locale)[1]!.captionStyle, locale).toBeUndefined();
      expect(captionOf(build('# Глава\n\n::resource{id="tab"}', locale, {}, [table])).captionLines!.length).toBe(1);
    }
  });
});

describe('dialogue', () => {
  it('holds the space after the opening dash', () => {
    const md = '— Куда вы идёте? — спросил он.';
    const text = (locale: string, extra: PostextConfig = {}) => build(md, locale, extra).blocks.find((b) => b.type === 'paragraph')!.lines.map((l) => l.text).join(' ');
    expect(text('ru').slice(0, 2)).toBe(`—${String.fromCharCode(0xa0)}`);
    expect(text('en').slice(0, 2)).toBe('— ');
    expect(text('ru', { bodyText: { wordTies: 'allow' } }).slice(0, 2)).toBe('— ');
  });

  it('ties short words to the next in a paragraph', () => {
    const doc = build(Array.from({ length: 40 }, () => 'Он шёл в дом и к саду, но не к реке.').join(' '), 'ru');
    const ends = doc.blocks.flatMap((b) => b.lines).map((l) => l.text.trim().split(/\s/).pop());
    expect(ends.filter((w) => w === 'в' || w === 'к' || w === 'не')).toEqual([]);
    expect(resolveAllConfig({ locale: 'ru' }).bodyText.wordTies).toBe('avoid');
  });
});
