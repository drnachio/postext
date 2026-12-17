// ═══ Postext Cookbook · Nº 222 · The same marks on right-to-left and vertical pages ═════
// https://postext.dev/en/cookbook/marks-on-rtl-and-vertical-pages
// Code: MIT · Text: original (CC BY 4.0) · Pictures: none
// Fonts: Noto Naskh Arabic, Noto Serif JP (SIL OFL 1.1) · Needs postext ≥ 1.139.3
//
// An Arabic page set right to left and a Japanese page set in vertical columns, each in
// postext-viewer, each with the same four marks: a highlight, a deletion, a replacement and a
// note. The host writes the marks the same way for both, as ranges of the Markdown; the
// engine turns them to follow each page's lines, and a list under each page says how.
import {
  buildDocument, withLoadedFonts, loadVerticalAlternates, rangeRects,
} from 'https://esm.sh/postext';
import { layoutAnnotations, paintAnnotations } from 'https://esm.sh/postext/annotate';
import { createViewer } from 'https://esm.sh/postext-viewer';

const LANG = 'en'; // @lang: the language of the labels; both pages are the same in each edition
const RECIPE = 'marks-on-rtl-and-vertical-pages';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region palette: ink on a warm paper, one accent per page, every colour linked by id
const palette = {
  ink: '#1e1b18', // text
  accent: '#2b4766', // the Arabic title's blue
  vermilion: '#a8392b', // 朱: the Japanese title
  muted: '#6b635b', // the quiet folios
  paper: '#fbf8f1', // a cream book paper
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'accent (defaults)', value: { hex: palette.accent, model: 'hex' } },
];
// #endregion
const [NASKH, MINCHO] = ['Noto Naskh Arabic', 'Noto Serif JP'];
const ink = { color: col('ink'), boldColor: col('ink'), italicColor: col('ink'),
  referenceColor: col('ink') };
const none = { elements: [] };

// #region pages: writingMode turns the Japanese lines; the locale sets the Arabic direction
// 'ja' with 'vertical-rl' sets each line top to bottom and the lines from right to left; 'ar'
// sets the text right to left. Nothing in the marks' code changes with either.
const config = { // the Japanese page
  locale: 'ja', // written out, never LANG (gotcha: ja-locale-tag)
  colorPalette,
  header: { elements: [
    { kind: 'text', id: 'folio', content: '{pageNumber}', writingMode: 'vertical-rl',
      fontFamily: MINCHO, fontSize: pt(7.5), color: col('muted'),
      placement: { anchor: { to: 'outer', edge: 'bottom' }, offset: { y: em(-1.5) } } },
  ] },
  footer: none,
  page: { sizePreset: 'custom', width: mm(105), height: mm(148), dpi: 200, // 文庫判
    backgroundColor: col('paper'), pageNumbering: { format: 'japanese-informal' },
    margins: { top: mm(15), bottom: mm(12), left: mm(10), right: mm(10) } },
  layout: { layoutType: 'single', writingMode: 'vertical-rl' },
  cjk: { lineBreak: 'ja-very-strict', hangingPunctuation: 'allow' },
  bodyText: { fontFamily: MINCHO, fontSize: pt(9.5), lineHeight: pt(18), ...ink,
    textAlign: 'justify', firstLineIndent: em(1), indentAfterHeading: true,
    avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: MINCHO, fontWeight: 600, color: col('vermilion'), levels: [
    { level: 1, fontSize: pt(13), lineSpan: 3, indent: em(2) }, // 3行取り, two characters down
  ] },
};
const arabic = { ...config, // the Arabic page: its own language, trim, face and mode
  locale: 'ar', // written out, never LANG (gotcha: arabic-locale-tag)
  header: none,
  footer: { elements: [
    { kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: NASKH, fontSize: pt(9),
      color: col('muted'), align: 'center',
      placement: { anchor: { to: 'page', edge: 'bottom' }, offset: { y: mm(-7.5) } } },
  ] },
  page: { sizePreset: 'custom', width: mm(120), height: mm(170), dpi: 150,
    backgroundColor: col('paper'),
    margins: { top: mm(14), bottom: mm(16), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: NASKH, fontSize: pt(12), lineHeight: pt(22), ...ink,
    textAlign: 'justify', optimalLineBreaking: true, firstLineIndent: em(1.5),
    indentAfterHeading: false, avoidWidows: true, avoidOrphans: true, avoidRunts: true },
  headings: { fontFamily: NASKH, fontWeight: 700, color: col('accent'), levels: [
    { level: 1, fontSize: pt(17), lineHeight: pt(25), marginTop: pt(0), marginBottom: pt(9) },
  ] },
};
// #endregion

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ ''; // content.<lang>.md: the Japanese page, the same in both
const arabicText = /* @content:arabic */ ''; // the Arabic page, the same in both

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = {
  'Noto Naskh Arabic': ['400', '700'], // the Arabic text and title, its marks' text
  'Noto Serif JP': ['400', '600'], // the Japanese text and title, its marks' text
};

// ─── 4 · Build & show ───────────────────────────────────────────────────────
// #region marks: one list of marks per page, written the same way for both scripts
// A mark is a range of the Markdown. `find` gives the range of a phrase that occurs once.
const find = (text, words) => ({ start: text.indexOf(words),
  end: text.indexOf(words) + words.length });
const marksOn = (text, [lit, cut, [was, now], noted]) => [
  { id: 'h', kind: 'highlight', range: find(text, lit) },
  { id: 's', kind: 'strike', range: find(text, cut) },
  { id: 'r', kind: 'replace', range: find(text, was), text: now },
  { id: 'n', kind: 'note', range: find(text, noted), label: '1' },
];
const arabicMarks = marksOn(arabicText,
  ['أربعين سنة', 'صغيرة', ['خشب الجوز', 'خشب الزان'], 'بورق ياباني رقيق']);
const japaneseMarks = marksOn(markdown, ['七十八歳', '一つずつ', ['丸一日', '二日'], '洗浄液']);
// #endregion

// Each face loads the files of the characters it sets, the marks' own text included.
const withMarks = (text, marks) => text + marks.map((m) => m.text ?? '').join('');
await loadFonts(FONTS, `${arabicText}${markdown}`);
await Promise.all([
  loadArabicFonts(FONTS, withMarks(arabicText, arabicMarks)),
  loadCjkFonts({ [MINCHO]: ['400', '600'] }, withMarks(markdown, japaneseMarks),
    { vertical: true }),
]);
const build = (text, settings) => withLoadedFonts(() => buildDocument({ markdown: text }, settings),
  { ...kitFonts(FONTS), text });
const arabicDoc = await build(arabicText, arabic);
const japaneseDoc = await build(markdown, config);
kitStatus(t({ en: 'The same marks, two writing modes', es: 'Las mismas marcas, dos escrituras' }));

// #region labels: what a screen reader hears, and the list's words, in the edition's language
const labels = t({
  en: { viewer: {}, // the viewer speaks English unless told otherwise
    kinds: { h: 'Highlight', s: 'Delete', r: 'Replace', n: 'Note' },
    pieces: ['piece', 'pieces'] },
  es: { viewer: { viewer: 'Páginas del documento', page: 'Página {n} de {count}' },
    kinds: { h: 'Resaltar', s: 'Suprimir', r: 'Sustituir', n: 'Nota' },
    pieces: ['trozo', 'trozos'] },
});
// #endregion

// #region answer: the marks laid out on each page, painted in a layer of the viewer
// layoutAnnotations follows the page's lines: a strike crosses a vertical column down its
// middle, a replacement's text reads right to left on the Arabic page and stands upright on
// the Japanese one, and a note's flag goes to the nearer margin, the foot of a vertical page.
const show = (id, doc, marks, fontFamily) => {
  const shapes = layoutAnnotations(doc, marks, { fontFamily, paper: palette.paper });
  createViewer(document.getElementById(id), {
    document: doc, zoom: 'fit-page', gap: 16, selectable: false, labels: labels.viewer,
    // A layer paints on the page in sheet px, the unit the shapes are in.
    layers: [{ id: 'marks', paint: (ctx, { pageIndex }) =>
      paintAnnotations(ctx, shapes, { pageIndex }) }],
  });
};
show('arabic', arabicDoc, arabicMarks, NASKH);
show('japanese', japaneseDoc, japaneseMarks, MINCHO);
// #endregion

// #region pieces: what rangeRects gives for each mark, and which way its first piece runs
// A quad runs in the line's own order, quad[0] to quad[1]: leftwards on the Arabic page,
// downwards on the Japanese one. A range broken across two lines or columns gives two pieces.
const way = ([a, b]) => (Math.abs(b.x - a.x) > Math.abs(b.y - a.y)
  ? (b.x < a.x ? '←' : '→') : (b.y > a.y ? '↓' : '↑'));
const span = (cls, text) => Object.assign(document.createElement('span'),
  { className: cls, textContent: text });
const list = (id, doc, text, marks) => document.getElementById(id).replaceChildren(
  ...marks.map((m) => {
    const pieces = rangeRects(doc, m.range);
    const [li, words] = [document.createElement('li'), document.createElement('bdi')];
    li.dataset.kind = m.kind;
    words.textContent = text.slice(m.range.start, m.range.end); // its own direction
    const meta = span('meta', `${pieces.length} ${labels.pieces[pieces.length === 1 ? 0 : 1]}`);
    meta.append(span('way', way(pieces[0].quad)));
    li.append(span('kind', labels.kinds[m.id]), words, meta);
    return li;
  }));
list('arabic-pieces', arabicDoc, arabicText, arabicMarks);
list('japanese-pieces', japaneseDoc, markdown, japaneseMarks);
// #endregion

document.getElementById('arabic-label').textContent = t({ en: 'Arabic · right to left',
  es: 'Árabe · de derecha a izquierda' });
document.getElementById('japanese-label').textContent = t({ en: 'Japanese · vertical',
  es: 'Japonés · en vertical' });

// @kit core fonts viewer cjk arabic · the Cookbook inlines cookbook/_kit/*.js here
