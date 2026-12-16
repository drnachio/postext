// ═══ Postext Cookbook · Nº 257 · Overlay exercises and keyless HTML ═══
// https://postext.dev/en/cookbook/overlay-workbook-keyless-quiz
// Code: MIT · Text: original (CC BY 4.0) · Exercises: overlay controls without embedded keys
// Fonts: Source Serif 4, Archivo (SIL OFL 1.1) · Needs postext ≥ 1.140.0
import {
  buildDocumentWithFonts, renderPageToCanvas, renderToHtml, exerciseAnswerKey,
} from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'overlay-workbook-keyless-quiz';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
const palette = {
  ink: '#1a2730', teal: '#1f5a6b', sea: '#e7f2f5',
  sand: '#f8f4ec', coral: '#b84a32', muted: '#5f6f79',
};
const col = (id) => ({ hex: palette[id], model: 'hex', paletteId: id });
const colorPalette = [
  ...Object.entries(palette).map(([id, hex]) => ({ id, name: id, value: { hex, model: 'hex' } })),
  { id: 'main-color', name: 'teal (defaults)', value: { hex: palette.teal, model: 'hex' } },
];
const SERIF = 'Source Serif 4';
const SANS = 'Archivo';
const below = (to, y) => ({ anchor: { to, edge: 'below' }, offset: { y: mm(y) } });

// #region answer: overlay frames on a composed page + keyless digital output
// Print frames draw the boxes and prompts; :::exercise{overlay} attaches
// interactive controls to #answer-1, #answer-2 and an explicit rect without
// adding print blocks. Setting exercises.digital.keys to 'omit' strips answers
// from student HTML while exerciseAnswerKey(doc) extracts the grading JSON.
const exercises = { digital: { keys: 'omit' } };

const worksheetTemplate = {
  id: 'worksheet', name: 'Coastal worksheet', area: 'content', header: false, footer: false,
  decoration: {
    elements: [
      {
        kind: 'box', id: 'top-bar',
        style: {
          backgroundColor: {
            kind: 'linear', angle: 90,
            stops: [{ offset: 0, color: col('teal') }, { offset: 1, color: col('ink') }],
          },
        },
        placement: { anchor: { to: 'page', edge: 'top-left' }, size: { width: 'fill', height: mm(10) } },
      },
      {
        kind: 'text', id: 'folio', content: '{pageNumber}', fontFamily: SANS,
        fontSize: pt(8), fontWeight: 700, color: col('teal'), align: 'right',
        placement: { anchor: { to: 'page', edge: 'bottom-right' }, offset: { x: mm(-16), y: mm(-10) } },
      },
    ],
  },
  frames: [
    { name: 'heading', takes: 'h1', placement: { anchor: { to: 'content', edge: 'top-left' } }, width: 'fill', height: 'auto' },
    { name: 'intro', flow: true, placement: below('#heading', 4), width: 'fill', height: mm(44) },
    { name: 'answer-1', placement: below('#intro', 6), width: 'fill', height: mm(32), style: 'answer-box', optional: true },
    { name: 'answer-2', placement: below('#answer-1', 6), width: 'fill', height: mm(46), style: 'answer-box', optional: true },
    { name: 'summary', placement: below('#answer-2', 6), width: 'fill', height: mm(34), style: 'note-box', optional: true },
  ],
};
// #endregion

const config = {
  locale: t({ en: 'en-gb', es: 'es' }),
  colorPalette,
  page: {
    sizePreset: 'custom', width: mm(180), height: mm(245), dpi: 150,
    margins: { top: mm(20), bottom: mm(20), left: mm(16), right: mm(16) },
  },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: {
    fontFamily: SERIF, fontSize: pt(10.5), lineHeight: pt(15), color: col('ink'),
    textAlign: 'left', firstLineIndent: mm(0), hyphenation: { enabled: true },
  },
  headings: {
    fontFamily: SANS, color: col('teal'), fontWeight: 700,
    levels: [
      { level: 1, fontSize: pt(19), lineHeight: pt(23), marginTop: pt(0), marginBottom: pt(3) },
      { level: 2, fontSize: pt(11), lineHeight: pt(14), color: col('coral'), marginTop: pt(6), marginBottom: pt(2) },
    ],
  },
  calloutStyles: [
    {
      id: 'answer-box', name: 'Answer frame', background: col('sea'),
      border: { width: pt(0.75), color: col('teal'), radius: mm(2.5) },
      padding: { top: mm(4), right: mm(5), bottom: mm(4), left: mm(5) },
      label: { position: 'top-left', color: col('sand'), background: col('teal'), fontFamily: SANS, fontSize: pt(7.5), fontWeight: 700 },
      body: { fontFamily: SERIF, fontSize: pt(9.8), lineHeight: pt(14), color: col('ink') },
    },
    {
      id: 'note-box', name: 'Field note', background: col('sand'),
      border: { width: pt(0.6), color: col('coral'), radius: mm(2.5) },
      padding: { top: mm(4), right: mm(5), bottom: mm(4), left: mm(5) },
      body: { fontFamily: SERIF, fontSize: pt(9.5), lineHeight: pt(13.5), color: col('ink') },
    },
  ],
  exercises,
  pageTemplates: [worksheetTemplate],
};

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { 'Source Serif 4': ['400', '400i', '700'], Archivo: ['600', '700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Tides & Coastal Zones', es: 'Mareas y zonas costeras' }) });

// #region keyless: student HTML without keys + teacher answer key JSON
const studentHtml = renderToHtml(doc, { mode: 'single', background: '#ffffff' });
const answerKey = exerciseAnswerKey(doc);
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
const panel = Object.assign(document.createElement('section'), {
  id: 'keyless-report',
  innerHTML: `
<style>#keyless-report{max-width:760px;margin:20px auto 0;padding:16px;color:#d9d5cc;font:13px/1.5 system-ui}
#keyless-report pre{background:#181c20;padding:12px;border-radius:6px;overflow:auto;color:#bfe3ec}</style>
<h3>${t({ en: 'Student HTML vs. server answer key', es: 'HTML del alumno frente a la clave del servidor' })}</h3>
<p>${t({ en: 'Overlay controls:', es: 'Controles superpuestos:' })}
<strong>${(studentHtml.match(/data-pt-exercise=/g) || []).length}</strong> ·
${t({ en: 'Embedded keys:', es: 'Claves incrustadas:' })}
<strong>${studentHtml.includes('"keys":"omit"') ? '0 (omit)' : 'present'}</strong></p>
<pre>${esc(JSON.stringify(answerKey, null, 2))}</pre>`,
});
document.getElementById('pages').after(panel);
// #endregion

// @kit core fonts viewer · the Cookbook inlines cookbook/_kit/*.js here
