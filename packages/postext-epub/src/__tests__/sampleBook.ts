// A real two-chapter book laid out in node for the integration tests and
// the EPUBCheck samples: a figure with alternative text, headings at two
// levels, a cross-reference into the other chapter and a page footer.

import fs from 'node:fs';
import { buildBundle } from 'postext';
import type { PostextConfig, Resource, VDTComicBalloon, VDTComicPage, VDTDesignTextBlock, VDTDocument } from 'postext';
import { fontPx } from './fontPx.js';

// Text measured with a fixed advance (half an em per character): stable
// line breaks without a font file or a DOM.
class StubCtx {
  font = '';
  letterSpacing = '0px';
  measureText(s: string) {
    const size = Number(fontPx(this.font)?.[1] ?? 16);
    return {
      width: [...s].length * size * 0.5,
      actualBoundingBoxAscent: size * 0.7,
      actualBoundingBoxDescent: size * 0.2,
      fontBoundingBoxAscent: size * 0.8,
      fontBoundingBoxDescent: size * 0.2,
    };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

export const LORA = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/fonts/Lora-Regular.ttf', import.meta.url)));
// 1×1 PNG.
export const PNG = Uint8Array.from(Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==', 'base64'));

const pt = (value: number) => ({ value, unit: 'pt' as const });

const config: PostextConfig = {
  page: { width: pt(360), height: pt(480), margins: { top: pt(24), bottom: pt(24), left: pt(24), right: pt(24) } },
  locale: 'en-us',
  // The poem's every second line numbered (#621), in both renditions.
  lineNumbers: { enabled: true, interval: 2 },
  footer: {
    elements: [{
      kind: 'text', id: 'pn', content: '{pageNumber}', fontSize: pt(8), overflow: 'ellipsis-end',
      placement: { anchor: { to: 'container', edge: 'bottom' }, size: { width: 'auto', height: 'auto' } },
    }],
  },
};

const resources: Resource[] = [{
  id: 'f1',
  typeId: 'figure',
  kind: 'bitmap',
  caption: 'A square.',
  altText: 'A red square on white',
  createdAt: 0,
  updatedAt: 0,
  bitmap: { fileId: 'f1.png', format: 'png', width: 400, height: 300 },
}];

const para = 'Body text that runs on for a while so the page fills and the paragraph wraps over several lines. ';
/** A poem set line by line (#620): two stanzas, an indent, a turnover. */
const SAMPLE_POEM = [
  ':::verse',
  'Whose woods these are I think I know.',
  '  His house is in the village though; this line runs on past the measure and turns over.',
  '',
  'He will not see me stopping here',
  '  To watch his woods fill up with snow.',
  ':::',
];

/** Tab stops (#622): a dot leader to a price flush right, and a rule to
 *  the end of the line. */
const SAMPLE_TABS = [
  'Soup of the day :tab{at=end align=end leader="."} 8.50',
  '',
  'Signed: :tab{at=end leader=rule}',
];

/** A code listing (#624): a language, a title, numbered lines, a
 *  highlighted one, a tab. */
const SAMPLE_CODE = [
  '```js {title="count.js" lineNumbers highlight="2"}',
  'for (let i = 0; i < 3; i++) {',
  '\tconsole.log(`line ${i}`); // print',
  '}',
  '```',
];

export const SAMPLE_CHAPTERS = [
  ['---', 'title: Sample book', 'author: Ada Lovelace', '---', '', '# Opening chapter {#opening}', '', `See :ref{id=f1} and the [closing words](#closing). ${para.repeat(3)}`, '', '::resource{id=f1}', '', '## A section', '', para.repeat(12)].join('\n'),
  // The chapter opens with a drop cap (#623).
  ['# Second chapter {dropcap}', '', `Back to the [opening](#opening). ${para.repeat(6)}`, '', '## Closing words {#closing}', '', para.repeat(4), '', ...SAMPLE_POEM, '', ...SAMPLE_TABS, '', ...SAMPLE_CODE].join('\n'),
];

export function sampleBook(): VDTDocument[] {
  return buildBundle({ chapters: SAMPLE_CHAPTERS.map((markdown) => ({ markdown })), config, resources });
}

/** Lay out chapters as a book with the sample page and a config of the
 *  caller's on top. */
export function layOutBook(chapters: string[], overrides: PostextConfig = {}): VDTDocument[] {
  return buildBundle({ chapters: chapters.map((markdown) => ({ markdown })), config: { ...config, ...overrides } });
}

/** Text wrap (#627): a figure with text running beside it on the right,
 *  a box on the left, in one column. */
export function wrapSampleBook(): VDTDocument[] {
  const figure = resources.find((r) => r.id === 'f1')!;
  return buildBundle({
    chapters: [{ markdown: ['# Beds', '', para.repeat(2), '', '::resource{id=f1}', '', para.repeat(6), '', ':::callout{wrap="left" width=0.4}', 'Sow thinly.', ':::', '', para.repeat(6), '', '## Later', '', para.repeat(2)].join('\n') }],
    config: { ...config, layout: { layoutType: 'single' } },
    resources: [{ ...figure, placement: { position: 'here', wrap: 'right', width: 0.4 } }],
  });
}

/** Journal tables (#625): the document's style and a named one set with
 *  booktabs rules, a head over two columns and group rules. */
export function booktabsSampleBook(): VDTDocument[] {
  const cell = (content: string, extra: Record<string, unknown> = {}) => ({ content, ...extra });
  const table = (id: string, styleId?: string): Resource => ({
    id,
    typeId: 'table',
    kind: 'table',
    caption: `Results ${id}.`,
    createdAt: 0,
    updatedAt: 0,
    table: {
      ...(styleId ? { styleId } : {}),
      model: {
        headerRowCount: 2,
        rows: [
          [cell('Model', { isHeader: true, rowSpan: 2 }), cell('Accuracy', { isHeader: true, colSpan: 2 }), cell('', { hiddenBy: { row: 0, col: 1 } })],
          [cell('', { hiddenBy: { row: 0, col: 0 } }), cell('Train', { isHeader: true }), cell('Test', { isHeader: true })],
          [cell('Baselines', { colSpan: 3 }), cell('', { hiddenBy: { row: 2, col: 0 } }), cell('', { hiddenBy: { row: 2, col: 0 } })],
          [cell('Linear'), cell('81.2'), cell('79.9')],
          [cell('Ours', { colSpan: 3 }), cell('', { hiddenBy: { row: 4, col: 0 } }), cell('', { hiddenBy: { row: 4, col: 0 } })],
          [cell('Deep'), cell('94.0'), cell('91.3')],
        ],
      },
    },
  });
  return buildBundle({
    chapters: [{ markdown: ['# Results', '', `See :ref{id=t1} and :ref{id=t2}. ${para.repeat(3)}`, '', '::resource{id=t1}', '', para.repeat(2), '', '::resource{id=t2}'].join('\n') }],
    config: {
      ...config,
      tableStyle: { rules: 'booktabs', headerBackgroundEnabled: false, groupRules: true },
      tableStyles: [{ id: 'grid', rules: 'grid', headerBackgroundEnabled: true }],
    },
    resources: [table('t1'), table('t2', 'grid')],
  });
}

/** Amiri (OFL), the subset the PDF backend's Arabic tests embed. */
export const AMIRI = new Uint8Array(fs.readFileSync(new URL('../../../postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf', import.meta.url)));

/** A right-to-left book (#402): Arabic chapters, right-bound, with Latin
 *  and digit runs, an English isolate naming its language, «(١)» notes,
 *  justified text stretched with kashidas, a `:::verse` poem and an
 *  English block. */
export const ARABIC_CHAPTERS = [
  [
    '# الفصل الأول',
    '',
    `قال الراوي إن الملك AAA كان يحكم سنة ١٤٤٥ هـ (2024 م)[^a]. ${'قال الراوي إن الملك شهريار كان يحكم بلاد الهند والصين، وكان له أخ اسمه شاه زمان. '.repeat(4)}`,
    '',
    'وقال الشيخ :ltr[the old man]{lang=en} ثم سكت وكتب جمـيل.',
    '',
    ':::verse{ornament="٭"}',
    'يا حرقة الدهر كفي || إن لم تكفي فعفي',
    'فلا بحظي أعطي || ولا بصنعة كفي',
    ':::',
    '',
    ':::paragraphs{dir=ltr}',
    'An English paragraph with the word كتاب in it.',
    ':::',
    '',
    '[^a]: حاشية NOTE-A.',
  ].join('\n'),
  ['# الفصل الثاني', '', 'قال الراوي إن الملك شهريار كان يحكم بلاد الهند والصين. '.repeat(10)].join('\n'),
];

export function arabicSampleBook(): VDTDocument[] {
  return buildBundle({
    chapters: ARABIC_CHAPTERS.map((markdown) => ({ markdown })),
    config: {
      ...config,
      locale: 'ar',
      bodyText: { fontFamily: 'Amiri', textAlign: 'justify' },
      headings: { fontFamily: 'Amiri' },
      footnotes: { markerTemplate: '({n})', numbering: 'page' },
    },
  });
}

/** A minimal MP4: just its `ftyp` box (`isom`), enough to be typed. */
export const MP4 = Uint8Array.from([
  0, 0, 0, 24, 0x66, 0x74, 0x79, 0x70, 0x69, 0x73, 0x6f, 0x6d, 0, 0, 2, 0,
  0x69, 0x73, 0x6f, 0x6d, 0x6d, 0x70, 0x34, 0x31,
]);

const videoResources: Resource[] = [
  {
    id: 'clip', typeId: 'video', kind: 'video', caption: 'The lamp turning.', altText: 'The lighthouse lamp turning at dusk',
    createdAt: 0, updatedAt: 0,
    video: { source: 'file', fileId: 'clip.mp4', format: 'mp4', poster: { fileId: 'f1.png', format: 'png', width: 400, height: 300 } },
  },
  {
    id: 'remote', typeId: 'video', kind: 'video', caption: 'The keeper speaks.', altText: 'An interview with the keeper',
    createdAt: 0, updatedAt: 0,
    video: { source: 'file', url: 'https://cdn.example.org/keeper.mp4', poster: { fileId: 'f1.png', format: 'png', width: 400, height: 300 } },
  },
  {
    id: 'talk', typeId: 'video', kind: 'video', caption: 'A talk on lamps.', altText: 'A talk on lighthouse lamps',
    createdAt: 0, updatedAt: 0,
    video: { source: 'youtube', url: 'https://youtu.be/dQw4w9WgXcQ', poster: { fileId: 'f1.png', format: 'png', width: 400, height: 300 } },
  },
  {
    id: 'reel', typeId: 'video', kind: 'video', caption: 'The reel, streamed.', altText: 'A reel of the lighthouse',
    createdAt: 0, updatedAt: 0,
    video: { source: 'file', url: 'https://media.example.org/reel/master.m3u8', poster: { fileId: 'f1.png', format: 'png', width: 400, height: 300 } },
  },
];

/** A chapter with four videos (#454): a self-hosted file the book carries,
 *  one that plays from its production address, a YouTube one and an HLS
 *  stream (#476). */
export function videoSampleBook(overrides: PostextConfig = {}): VDTDocument[] {
  const markdown = ['# Videos', '', `The lamp in :ref{id=clip}, the keeper in :ref{id=remote}, a talk in :ref{id=talk} and the reel in :ref{id=reel}. ${para.repeat(2)}`, '', para.repeat(6)].join('\n');
  return buildBundle({ chapters: [{ markdown }], config: { ...config, ...overrides }, resources: videoResources });
}

/** A vertical Japanese book (#428), right-bound: furigana (mono, group),
 *  sesame 傍点, side lines, numbers set upright, a !? pair, an author's
 *  tate-chū-yoko, a warichu note, a book title, the space after ？, and
 *  notes. Measured with the stub (no Japanese face is embedded). */
export const JAPANESE_CHAPTERS = [
  [
    '# 第一章　先生と私',
    '',
    `私はその人を常に{先生|せん|せい}と呼んでいた。:ruby[鎌倉]{rt="かまくら" group}の海岸で、*知り合い*になったのは${'明治の末、十二月の頃である。'.repeat(2)}`,
    '',
    `なぜ？それは:sideline[誰にも分からない]。なに!?と言って、:book[こころ]を第:tcy[100]号の雑誌で読んだのは12月のことだった[^1]。`,
    '',
    `私は:warichu[注記]{open="（" close="）"}先生の家を訪ねた。${'先生は静かに笑っていた。'.repeat(8)}`,
    '',
    '[^1]: 注の本文、2026年。',
  ].join('\n'),
  ['# 第二章　両親と私', '', '家に帰ると、父は病床にあった。'.repeat(12)].join('\n'),
];

export function japaneseSampleBook(): VDTDocument[] {
  return buildBundle({
    chapters: JAPANESE_CHAPTERS.map((markdown) => ({ markdown })),
    config: {
      ...config,
      locale: 'ja',
      layout: { writingMode: 'vertical-rl' },
      page: { ...config.page, binding: 'right' },
    },
  });
}

/** A comic page (#565) between two paragraphs: three panels of the sample
 *  picture (one slanted, one mirrored), lettered as the lettering engine
 *  letters them — a join group of two balloons, a caption and a sound
 *  effect — and the cast's names. `direction: 'rtl'` reads the page right
 *  to left (a manga). */
export function comicSampleBook(direction: 'ltr' | 'rtl' = 'ltr'): VDTDocument[] {
  const chapter = [
    '# A comic',
    '',
    `Before the page. ${para}`,
    '',
    ':::page{split="40 [55~45 | *] / *" #street}',
    '::panel{art=f1 #first}',
    '::panel{art=f1 mirror alt="Ana at the door"}',
    '::panel{art=f1 border=none}',
    ':::',
    '',
    `After the page. ${para}`,
  ].join('\n');
  const docs = buildBundle({
    chapters: [{ markdown: chapter }],
    config: { ...config, comics: { readingDirection: direction, cast: [{ id: 'ana', name: 'Ana' }] } },
    resources,
  });
  for (const doc of docs) {
    for (const page of doc.pages) {
      if (page.comic) page.comic.balloons = sampleBalloons(page.comic);
    }
  }
  return docs;
}

function sampleText(t: string, x: number, y: number): VDTDesignTextBlock {
  return { kind: 'text', bbox: { x, y, width: 60, height: 14 }, fontString: '400 10px "Lora"', color: '#111111', clip: false, lines: [{ text: t, xOffset: 0, baselineY: y + 10, width: 50 }] };
}

function sampleBalloons(comic: VDTComicPage): VDTComicBalloon[] {
  const [a, b] = [comic.panels[0]!.bbox, comic.panels[1]!.bbox];
  return [
    { id: 'b1', panelIndex: 0, order: 0, kind: 'balloon', style: 'speech', speaker: 'ana', sourceStart: 0, sourceEnd: 1, group: 0,
      shape: { d: `M${a.x + 8} ${a.y + 8}h60v20h-60Z M${a.x + 70} ${a.y + 8}h60v20h-60Z`, fill: '#ffffff', stroke: '#111111', strokeWidth: 1 },
      text: [sampleText('Did you hear', a.x + 8, a.y + 10)], bbox: { x: a.x + 8, y: a.y + 8, width: 60, height: 20 } },
    { id: 'b2', panelIndex: 0, order: 1, kind: 'balloon', style: 'speech', speaker: 'ana', sourceStart: 2, sourceEnd: 3, group: 0,
      text: [sampleText('that?', a.x + 70, a.y + 10)], bbox: { x: a.x + 70, y: a.y + 8, width: 60, height: 20 } },
    { id: 'c1', panelIndex: 1, order: 0, kind: 'caption', style: 'caption', sourceStart: 4, sourceEnd: 5, group: 1,
      shape: { d: `M${b.x} ${b.y}h70v16h-70Z`, fill: '#fff3c4', stroke: '#111111', strokeWidth: 1 },
      text: [sampleText('Lyon, 1943.', b.x + 2, b.y + 2)], bbox: { x: b.x, y: b.y, width: 70, height: 16 } },
    { id: 's1', panelIndex: 1, order: 1, kind: 'sfx', style: 'sfx', sourceStart: 6, sourceEnd: 7, group: 2, rotate: -8, halo: { width: 1.5, color: '#ffffff' },
      text: [sampleText('KRAK', b.x + 20, b.y + 40)], bbox: { x: b.x + 20, y: b.y + 40, width: 40, height: 16 } },
  ];
}

/** A strip in the text and a two-page spread (#566, #567): the strip
 *  between two paragraphs, the spread's middle panel across the spine. */
export function stripSpreadSampleBook(): VDTDocument[] {
  const chapter = [
    '# Strips and spreads',
    '',
    `Before the strip. ${para}`,
    '',
    ':::strip{split="* | *" aspect=3}',
    '::panel{art=f1}',
    '::panel{art=f1 alt="The second panel of the strip"}',
    ':::',
    '',
    `After the strip. ${para}`,
    '',
    ':::page{spread split="40 / * [* | * | *]"}',
    '::panel{art=f1}',
    '::panel',
    '::panel{art=f1 alt="Across the spine"}',
    '::panel',
    ':::',
    '',
    'After the spread.',
  ].join('\n');
  const docs = buildBundle({ chapters: [{ markdown: chapter }], config: { ...config, comics: {} }, resources });
  for (const doc of docs) {
    for (const page of doc.pages) {
      const c = page.comic;
      if (!c?.spread) continue;
      // A balloon in panel 2 on each page: read in panel order.
      const p = c.panels.find((q) => q.index === 2);
      if (!p) continue;
      const x = c.spread === 'left' ? p.bbox.x + 4 : p.bbox.x + p.bbox.width - 64;
      c.balloons = [{ id: `s-${c.spread}`, panelIndex: 2, order: c.spread === 'left' ? 0 : 1, kind: 'caption', style: 'caption', sourceStart: 0, sourceEnd: 1, group: c.spread === 'left' ? 0 : 1,
        text: [sampleText(c.spread === 'left' ? 'Meanwhile,' : 'far away.', x, p.bbox.y + 4)], bbox: { x, y: p.bbox.y + 4, width: 60, height: 14 } }];
    }
  }
  return docs;
}

/** Captioned strips (#590): a numbered one, narrower than the measure and
 *  named by a `:ref`, and a plain one. */
export function stripCaptionSampleBook(): VDTDocument[] {
  const chapter = [
    '# Captioned strips',
    '',
    `As :ref{id="morning"} shows. ${para}`,
    '',
    ':::strip{split="* | *" aspect=3 width=80% caption="A *quiet* morning." type=figure id=morning}',
    '::panel{art=f1 alt="The kitchen"}',
    '::panel{art=f1 alt="The garden"}',
    ':::',
    '',
    `Between the strips. ${para}`,
    '',
    ':::strip{split="* | * | *" caption="Three panels, no number."}',
    '::panel{art=f1 alt="One"}',
    '::panel',
    '::panel',
    ':::',
    '',
    'After the strips.',
  ].join('\n');
  return buildBundle({ chapters: [{ markdown: chapter }], config: { ...config, comics: {} }, resources });
}


/** A spread template (#861): a band across the spine and a card on each
 *  page, after a page of text. */
export function composedSpreadSampleBook(): VDTDocument[] {
  const mm = (value: number) => ({ value, unit: 'mm' as const });
  return buildBundle({
    chapters: [{ markdown: ['# A spread', '', para, '', '::::page{template="tl" spread}', ':::frame{slot="band"}', 'Across the spine', ':::', '', ':::frame{slot="left"}', 'The left card.', ':::', '', ':::frame{slot="right"}', 'The right card.', ':::', '::::', '', 'After the spread.'].join('\n') }],
    config: {
      ...config,
      pageTemplates: [{
        id: 'tl', spread: true, gutter: mm(6), grid: { columns: 4, rows: 4, columnGap: mm(8) },
        frames: [
          { name: 'band', crossGutter: true, grid: { col: 1, row: 1, cols: 4 } },
          { name: 'left', grid: { col: 1, row: 2 } },
          { name: 'right', grid: { col: 4, row: 2 } },
        ],
      }],
    } as PostextConfig,
  });
}

/** Exercises of every kind (#1231): a word bank and blanks, choice, true
 *  or false, an inline choice, a match, an order, a scramble, a sort, a
 *  mark, an open question with its solution, a word search, a crossword
 *  and operations in columns. */
export const EXERCISE_CHAPTER = [
  '# Plants', '',
  ':::exercise{bank}', 'Complete the sentences.', '', '1. The roots take in [[water]].', '2. The leaves make [[food]] & sugar.', '', '::bank[stones]', ':::', '',
  ':::exercise', 'Choose.', '', '1. Which part is under the ground?', '   - [ ] The stem', '   - [x] The root', '2. What do leaves need?', '   - [x] Light', '   - [ ] Noise', ':::', '',
  ':::exercise{type=truefalse}', 'True or false?', '', '- [x] Plants are alive.', '- [ ] Roots make food.', ':::', '',
  ':::exercise', 'Circle: plants [[grows | (grow)]] towards the light.', ':::', '',
  ':::exercise', 'Join.', '', '- Bee -> Hive', '- Bird -> Nest', '- Spider -> Web', ':::', '',
  ':::exercise{type=order}', 'Order.', '', '1. The seed sprouts.', '2. The stem grows.', '3. Flowers open.', ':::', '',
  ':::exercise{type=scramble}', 'Put the words in order.', '', '- Plants / need / water', ':::', '',
  ':::exercise{type=sort}', 'Sort.', '', '- Root: carrot, radish', '- Leaf: lettuce, spinach', ':::', '',
  ':::exercise{type=mark mark=circle}', 'Circle the verbs: the girl [[waters]] the plants.', ':::', '',
  ':::exercise{type=open lines=2}', 'Why do plants need light?', '', ':::solution', 'To make their food.', ':::', ':::', '',
  ':::exercise{type=wordsearch}', 'Find the words.', '', '- ROOT', '- LEAF', '- STEM', ':::', '',
  ':::exercise{type=crossword}', 'Solve.', '', '- SUN: Our star', '- NEST: A home for birds', '- STEM: It holds the plant up', ':::', '',
  ':::exercise{type=arithmetic}', 'Work out.', '', '- 345 + 278', '- 864 ÷ 4', ':::',
].join('\n');

export function exerciseSampleBook(): VDTDocument[] {
  return layOutBook([EXERCISE_CHAPTER], { layout: { layoutType: 'single' } });
}

/** A glossary (#1988): abbreviations and terms used in one chapter, the
 *  list in the next. */
export const GLOSSARY_CHAPTERS = [
  [':::terms', 'pdfua:', '  short: PDF/UA', '  long: PDF for Universal Accessibility', '  description: The ISO standard for accessible PDF.', 'kerning:', '  term: kerning', '  description: The space between a pair of letters.', ':::', '', '# Tagging', '', 'We tag for :gls{pdfua}. Later uses read :gls{pdfua}, and :gls{kerning} is defined.', '', para.repeat(2)].join('\n'),
  ['# Glossary', '', ':::glossary', ''].join('\n'),
];

export function glossarySampleBook(): VDTDocument[] {
  return layOutBook(GLOSSARY_CHAPTERS, { layout: { layoutType: 'single' } });
}

/** A ring the box icons sample (#1478) paints in each box's colour. */
export const RING_SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="none" stroke="#000"/></svg>';

/** Box icons (#1478): a ring picture painted in two colours, over a side
 *  stripe and on a corner, a glyph in a column of its own and a drawn dot,
 *  and an exercise set in a box with an icon. */
export function boxIconsSampleBook(): VDTDocument[] {
  const hex = (h: string) => ({ hex: h, model: 'hex' as const });
  const ring: Resource = { id: 'ring', typeId: 'image', kind: 'svg', createdAt: 0, updatedAt: 0, svg: { fileId: 'ring.svg', width: 10, height: 10 } };
  const box = (type: string, title: string) => [`:::callout{type="${type}" title="${title}"}`, para, ':::', ''];
  return buildBundle({
    chapters: [{ markdown: ['# Boxes', '', para, '', ...box('key', 'Key points'), ...box('badge', 'Note'), ...box('warn', 'Careful'), ...box('dot', 'Aside'), ':::exercise{style=ex}', 'Choose.', '', '- [x] Yes', '- [ ] No', ':::'].join('\n') }],
    config: {
      ...config,
      layout: { layoutType: 'single' },
      calloutStyles: [
        { id: 'key', stripe: { enabled: true, side: 'left', width: pt(12), color: hex('#b8c2d4') }, icon: { kind: 'resource', resourceId: 'ring', size: pt(10), tint: hex('#336699') } },
        { id: 'badge', border: { enabled: true, width: pt(1), color: hex('#999999') }, icon: { kind: 'resource', resourceId: 'ring', size: pt(12), position: 'corner', cornerSide: 'right', tint: hex('#aa3300') } },
        { id: 'warn', icon: { kind: 'glyph', glyph: '!', size: pt(12), color: hex('#aa0000') } },
        { id: 'dot', stripe: { enabled: true, side: 'end', width: pt(8), color: hex('#dddddd') }, icon: { kind: 'shape', shape: 'dot', size: pt(6), color: hex('#336699') } },
      ],
      exerciseStyles: [{ id: 'ex', box: 'warn' }],
    },
    resources: [ring],
  });
}

/** A diagram whose nodes link (#1971): one to the web, one to a heading
 *  of the book, a tooltip on each, and a sequence diagram shown whole. */
export function diagramSampleBook(): VDTDocument[] {
  const markdown = [
    '# Diagrams', '', para, '',
    '```mermaid {#fig-links caption="Where to read on"}',
    'flowchart LR',
    '  A[Guide] --> B[Search]',
    '  click A "https://example.org/guide" "Open the guide"',
    '  click B "#sec-search" "How search works"',
    '```', '',
    '```mermaid {reveal=steps}',
    'sequenceDiagram',
    '  Reader->>Book: Open',
    '  Book-->>Reader: Page',
    '```', '',
    '## Search {#sec-search}', '', para,
  ].join('\n');
  return buildBundle({ chapters: [{ markdown }], config, resources });
}
