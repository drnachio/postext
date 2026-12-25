// Writes wording.json: sample findings and the line `formatWarning` gives
// each, for the native engine to be compared against character by character.
// Run from the repository root: bun rust/migration/findings/wording.ts
import { strict as assert } from 'node:assert';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { formatWarning } from '../../../packages/postext/src/pipeline/contentWarnings/formatWarning.ts';

type Fields = Record<string, unknown>;
const samples: Fields[] = [];

/** Adds a finding, and one more per patch laid over it (`undefined` takes a field away). */
function add(kind: string, base: Fields = {}, ...patches: Fields[]): void {
  for (const patch of [{}, ...patches]) {
    const all: Fields = { kind, ...base, ...patch };
    samples.push(Object.fromEntries(Object.entries(all).filter(([, v]) => v !== undefined)));
  }
}
const mm = (value: number) => ({ value, unit: 'mm' });

// Where a finding lies, at the end of the line.
const places: Fields[] = [
  { pageIndex: 0 }, { sourceStart: 0 }, { documentIndex: 0 }, { pageIndex: 2, sourceStart: 314, sourceEnd: 320 },
  { documentIndex: 1, pageIndex: 11 }, { documentIndex: 1, pageIndex: 11, sourceStart: 7 },
];
add('calloutOverflow', { columnIndex: 0, overflowPx: 12 }, ...places, { overflowPx: 0.5 }, { overflowPx: 2.5 }, { overflowPx: 3.4999 }, { overflowPx: -2.5 }, { overflowPx: 1234.5678 });
add('aKindOfTomorrow', {}, ...places, { style: 'x' });
// Kinds of the types that the switch leaves to its default line.
add('lineNumberOverlap', { number: '12', pageIndex: 3 });
add('duplicateAnchor', { anchorId: 'mapa', sourceStart: 5 });
add('videoWithoutPoster', { resourceId: 'v' });
add('videoWithoutUrl', { resourceId: 'v' });
add('videoUrlInvalid', { resourceId: 'v', url: 'x' });
add('rotateIgnoredVertical', { resourceId: 't' });
for (const kind of ['unknownConfigValue', 'unknownNumerals', 'lineNumbersUnsupported', 'pdfConformanceConflict']) add(kind, { path: 'a.b', value: 'x', used: 'y' });

// Composed pages: identity, jumps, overlays (composedExtraWarnings.ts).
add('duplicatePageId', { id: 'portada', firstPageIndex: 0 }, { pageIndex: 4, sourceStart: 90 });
add('duplicatePageLabel', { label: 'xii', firstPageIndex: 11 }, { pageIndex: 12 });
add('pageLabelOutOfSequence', { label: '9', previousLabel: '7', expectedLabel: '8' }, { pageIndex: 8 });
add('continueTargetMissing', { template: 'noticia', frame: 'texto', fenceIndex: 0, target: 'sigue', configPath: '/x' }, { before: true }, { fromChapter: 0 }, { fromChapter: 2, before: true, pageIndex: 1 });
add('spreadMismatch', { template: 'doble', fenceIndex: 0, fence: false, templateSpread: true }, { templateSpread: false, fence: true, pageIndex: 6 });
add('overlayOutsideComposedPage', { exercise: 0 }, { anchor: 'ej-1' }, { anchor: '' }, { sourceStart: 44 });
add('overlayFrameUnknown', { template: 'ficha', frame: 'hueco', fenceIndex: 0, known: [] }, { slot: 'a' }, { slot: '' }, { known: ['uno'] }, { slot: 'b', known: ['uno', 'año'], pageIndex: 0 });
add('overlayRegionMissing', { template: 'ficha', slot: 'a', fenceIndex: 0 }, { sourceStart: 1 });
add('overlayRegionOutOfBounds', { template: 'ficha', slot: 'a', fenceIndex: 0, excessMm: 3 }, { excessMm: 0.7 });
add('overlayRegionOverlap', { template: 'ficha', slot: 'a', withSlot: 'b', fenceIndex: 0, overlapMm2: 12.5 }, { overlapMm2: 40 });
add('decorationPairOverlap', { template: 'ficha', fenceIndex: 0, element: 'banda', withElement: 'número', overlapMm2: 4, displacementMm: 1.5, displacementPt: 4.3, direction: 'up' }, { direction: 'left', displacementMm: 2, displacementPt: 6, pageIndex: 0 });
add('imageSliceClamped', { element: 'marco', resourceId: 'orla', axis: 'both', insetsMm: 20, availableMm: 12.5 }, { axis: 'x' }, { axis: 'y', pageIndex: 3 });

// References of the text to things the book does not have.
for (const usage of ['embed', 'cellImage', 'ref']) add('unknownResourceId', { resourceId: 'fig-ñ', usage }, { inResource: 'tabla' }, { inResource: '' }, { pageIndex: 1, sourceStart: 314 });
for (const construct of ['table', 'image', 'break', 'referenceLink', 'autolink']) add('gfmConverted', { construct }, { resourceId: 'gfm-1', sourceStart: 12 });
add('gfmImageUnresolved', { src: 'fotos/río.png', resourceId: 'río' }, { src: '' });
add('gfmInlineImage', { src: 'a.png' }, { src: '', sourceStart: 0 });
add('invalidFrontmatter', { message: 'bad indentation of a mapping entry (2:3)' }, { sourceStart: 0 });
add('unknownDirective', { name: 'nota' });
add('unknownCitationKey', { key: 'doe2020' });
add('citationsUnavailable');
add('referencesUnreadable', { message: 'línea 3: falta «}»' });
add('malformedEmbed', { name: 'resource' });
add('unknownParagraphStyle', { style: 'entradilla' });
add('chapterStyleUnknown', { style: 'poesía', source: 'part' }, { source: 'frontmatter' });
add('partStyleMidChapter', { style: 'anexo' }, { source: 'section' }, { source: 'section', style: '' }, { style: '' });
add('unknownCalloutType', { type: 'aviso' }, { attribute: 'style' });
add('exerciseUnknownType', { type: 'puzle' });
add('exerciseUnknownStyle', { style: 'azul' });
add('exerciseNoAnswer', { exerciseKind: 'choice' });
add('exerciseUnreadItem', { text: '— ¿qué?' });
add('exerciseNested');
add('exerciseWordUnplaced', { word: 'ÁRBOL' });
add('solutionOutside');
add('templateUnknown', { template: '', fenceIndex: 0 }, { template: 'portadilla' });
add('slotUnknown', { template: 'ficha', slot: 'pie', fenceIndex: 0 }, { frame: 'cuerpo' }, { frame: '' });
add('repeatOverflow', { template: 'ficha', group: 'rejilla', frame: 'celda', item: 2, max: 1, fenceIndex: 0 }, { flowFrame: 'cuerpo' }, { flowFrame: '' }, { item: 5, max: 4 }, { max: 0 });
add('lookUnknown', { template: 'ficha', frame: 'dato', look: 'roja', fenceIndex: 0 }, { suggestion: 'rojo' }, { suggestion: '' });
add('moduleUnknown', { template: 'hoja', module: 'caja', name: 'caja-1', reason: 'unknown', fenceIndex: 0 }, { module: '' }, { reason: 'notModule' }, { reason: 'noGroup' });
add('moduleAsPage', { template: 'caja', fenceIndex: 0 });
add('moduleNested', { template: 'caja', module: 'nota', fenceIndex: 0 });
add('moduleNameRejected', { template: 'hoja', module: 'caja', name: 'uno', used: 'uno-2', reason: 'taken', fenceIndex: 0 }, { name: 'a b', used: 'a-b', reason: 'invalid' });
add('slotEmpty', { template: 'ficha', frame: 'dato', fenceIndex: 0 });

// Frames of composed pages, the steps tried and the changes proposed (reflowLog.ts).
const overflow = { template: 'ficha', frame: 'dinero', fenceIndex: 0, overflowMm: 8, configPath: '/x', stepsTried: [], scale: 1, proposals: [] };
const overflowFixes: Fields[] = [
  { kind: 'allowShrink', path: '/x', value: 0.85 },
  { kind: 'allowShrink', path: '/x', value: 0.825, word: 'whole' },
  { kind: 'allowShrink', path: '/x', value: 0.9, word: 'divided', also: [] },
  { kind: 'allowShrink', path: '/x', value: 0.5, also: [{ path: '/y', value: true }] },
  { kind: 'allowShrink', path: '/x', value: 0.875, word: 'whole', also: [{ path: '/y', value: true }] },
  { kind: 'raiseMax', path: '/x', value: mm(64) },
  { kind: 'raiseMax', path: '/x', value: { value: 12.345, unit: 'pt' } },
  { kind: 'lowerMin', path: '/x', value: mm(40.04), frame: 'gasto' },
  { kind: 'continueNextPage', path: '/x', value: 'next-page' },
  { kind: 'useTemplate', value: 'ficha-larga' },
  { kind: 'shortenText', value: 120 },
  { kind: 'fixOfTomorrow' },
];
add('frameOverflow', overflow,
  { stepsTried: undefined, proposals: undefined }, { locale: 'es' }, { locale: '' }, { overflowMm: 2.4, pageIndex: 5 },
  { stepsTried: ['free'] },
  { stepsTried: ['free', 'push', 'scaleImages', 'redistribute', 'shrinkText', 'continue'] },
  { stepsTried: ['free', 'push', 'scaleImages', 'redistribute', 'shrinkText', 'continue'], scale: 0.9, imageScale: 0.6667 },
  { stepsTried: ['scaleImages', 'shrinkText'], scale: 0.87654, imageScale: 1, locale: 'zh' },
  { stepsTried: ['shrinkText'], scale: undefined }, { stepsTried: ['stepOfTomorrow'] },
  ...overflowFixes.map((p) => ({ proposals: [p] })),
  { stepsTried: ['push'], proposals: overflowFixes.slice(4, 7) });
add('frameCovered', { template: 'ficha', frame: 'texto', coveredBy: 'foto', fenceIndex: 0, configPath: '/x', coveredByPath: '/y', overlapMm2: 35, proposals: [] },
  { proposals: undefined }, { text: 'El año' }, { text: '' }, { picture: 'río' }, { picture: '' }, { text: 'a', picture: 'b' },
  { locale: 'es', overlapMm2: 3.25, pageIndex: 0 }, { locale: '' },
  { proposals: [{ kind: 'layer', path: '/x', value: 0 }] }, { proposals: [{ kind: 'layer', path: '/x', value: -1 }, { kind: 'exclude', path: '/y', value: 'push' }] },
  { proposals: [{ kind: 'move', frame: 'foto', dxMm: 3, dyMm: 0 }] }, { proposals: [{ kind: 'move', frame: 'foto', dxMm: -2.5, dyMm: 0 }] },
  { proposals: [{ kind: 'move', frame: 'foto', dxMm: 0, dyMm: 4 }] }, { proposals: [{ kind: 'move', frame: 'foto', dxMm: 0, dyMm: -4.1 }] },
  { proposals: [{ kind: 'move', frame: 'foto', dxMm: 1, dyMm: -1 }] }, { proposals: [{ kind: 'move', frame: 'foto', dxMm: 0, dyMm: 0 }] },
  { proposals: [{ kind: 'fixOfTomorrow' }] });
add('decorationOverlap', { template: 'ficha', frame: 'texto', fenceIndex: 0, configPath: '/x', element: 'cifra', decorationText: '2030', overlapMm2: 6 },
  { decorationText: '' }, { decorationText: undefined }, { text: 'Año' }, { text: '' }, { locale: 'ca', overlapMm2: 0.4, pageIndex: 2 }, { locale: '' });
add('frameOutsideArea', { template: 'ficha', frame: 'foto', fenceIndex: 0, configPath: '/x', past: 'trim', excessMm: 5, sides: { top: 5 }, proposals: [] },
  { past: 'bleed', excessMm: 1.2, sides: { left: 1.2 } }, { past: 'frame', target: 'caja' }, { past: 'group' }, { past: 'group', target: '' },
  { sides: {} }, { sides: undefined, proposals: undefined }, { sides: { left: 4, bottom: 3.5, right: 2, top: 1 } }, { sides: { bottom: 0 } },
  { locale: 'es', pageIndex: 1 }, { locale: '' },
  { proposals: [{ kind: 'maxHeight', path: '/x', value: mm(52) }] }, { proposals: [{ kind: 'minHeight', path: '/x', value: mm(30.26), frame: 'caja' }] },
  { proposals: [{ kind: 'continueNextPage', path: '/x', value: 'next-page' }] }, { proposals: [{ kind: 'fixOfTomorrow' }] },
  { proposals: [{ kind: 'maxHeight', path: '/x', value: mm(52) }, { kind: 'move', frame: 'foto', dxMm: 2, dyMm: 1.5 }] });
add('frameContinuationLimit', { template: 'ficha', frame: 'texto', fenceIndex: 0, pages: 20, overflowMm: 31.5, configPath: '/x' }, { pages: 1, overflowMm: 4 });

// Labels over pictures. The first six known anchors are named.
const seven = ['a1', 'a2', 'a3', 'a4', 'a5', 'a6', 'a7'];
add('labelAnchorUnknown', { resourceId: 'mapa', anchor: 'río', known: [] }, { known: ['sol'] }, { known: seven.slice(0, 6) }, { known: seven }, { locale: 'es', pageIndex: 0 }, { locale: '' },
  { connector: 'c1', frame: 'foto' }, { connector: 'c1' }, { connector: '', frame: '' }, { connector: 'c1', frame: 'foto', resourceId: '' },
  { connector: 'c1', frame: 'foto', known: ['sol', 'mar'], locale: 'es' }, { connector: 'c1', frame: 'foto', known: seven.slice(0, 6), locale: '' }, { connector: 'c1', frame: 'foto', known: seven });
add('anchorUnlabelled', { resourceId: 'mapa', anchor: 'río', style: 'agua' }, { locale: 'es' }, { locale: '' });
add('labelOverflow', { resourceId: 'mapa', text: 'Océano', widthPct: 0, scale: 0.8 }, { widthPct: 25 }, { widthPct: 12.5, scale: 0.625 }, { anchor: 'mar' }, { anchor: '', locale: '' }, { anchor: 'mar', locale: 'es', scale: 1 });
add('labelOverlap', { resourceId: 'mapa', text: 'Océano', with: 'Río', count: 1 }, { anchor: 'mar', locale: 'es', withAnchor: 'río', count: 3 }, { anchor: '', locale: '', withAnchor: '' },
  { withSymbol: 0 }, { withSymbol: 4, count: 2, anchor: 'mar', locale: 'fr' }, { withSymbol: 4, anchor: '', locale: '' });

// Markup of the text.
add('pageFenceLength');
add('columnsFlowUnknown', { value: 'zigzag' });
add('dieCutUnknown', { die: '', known: [] }, { die: 'arco' }, { die: 'arco', known: ['onda'] }, { die: 'arco', known: ['onda', 'círculo'] });
add('paperAttributeInvalid', { key: 'color', value: 'rojizo' });
add('headingClaimsColumn', { level: 1 }, { element: 'banda' }, { element: '' });
add('figureWordsShared', { resourceId: 'mapa', words: ['alt'] }, { words: ['caption'] }, { words: ['alt', 'caption', 'note'] });
for (const kind of ['unknownChipStyle', 'unknownCharacterStyle', 'unknownMarkStyle']) add(kind, { style: 'vívido' }, { inResource: 'tabla' }, { inResource: '' });
add('undefinedFootnote', { id: 'n1' });
add('unusedFootnote', { id: 'n1' });
add('indexMarkInvalid');
add('indexSeeUnknown', { target: 'Ríos', index: '' }, { index: 'lugares' });
add('indexRangeUnclosed', { term: 'agua', missing: 'end', index: '' }, { missing: 'start' });
add('indexReadingMissing', { term: '漢字', index: '' });
add('listCaptionMissing', { resourceId: 'mapa', typeId: 'figure' });
add('listCaptionLonger', { resourceId: 't1', typeId: 'table' });
add('unknownHeadingStyle', { style: 'apéndice', level: 2 });
add('unknownTableStyle', { styleId: 'rayada', resourceId: 't1' });
add('fullwidthMarkup', { typed: '：ｒｅｆ', ascii: ':ref' });
add('attributeKeyInvalid', { key: 'tamaño' });
add('tabInVerticalText');
add('raggedTableGrid', { resourceId: 't1', reason: 'spanOverlap', row: 0, col: 1, count: 1 }, { count: 2 }, { reason: 'missingCells' }, { reason: 'missingCells', row: 4, count: 5, pageIndex: 2 });

// Pictures and faces.
add('missingImage', { fileId: 'a.png', pageIndex: 0 }, { resourceId: 'mapa' }, { resourceId: '' }, { documentIndex: 2 });
add('svgFontUnavailable', { fileId: 'a.svg', family: 'Lato', weight: 400, style: 'normal' }, { resourceId: 'mapa', style: 'italic', weight: 700 });
add('svgFontsTooLarge', { fileId: 'a.svg', bytes: 3000000, maxBytes: 2097152 }, { resourceId: 'mapa', bytes: 1536, maxBytes: 512 });
const face = { family: 'Noto Serif', weight: 400, style: 'normal' };
add('fontFallback', { ...face, reason: 'missing' }, { reason: 'synthesized' }, { style: 'italic', weight: 650 }, { reason: 'synthesized', style: 'italic' });
add('glyphFallback', { ...face, characters: ['漢'], count: 1 }, { characters: ['α', 'β'], count: 2 }, { characters: ['α', 'β'], count: 9 }, { style: 'italic', supplier: 'Arial' },
  { supplier: '' }, { supplier: 'serif' }, { supplier: 'Sans-Serif' }, { supplier: ' system-ui ' }, { supplier: '-apple-system' }, { characters: [], count: 0 });
add('glyphFallbackAt', { ...face, characters: ['∮', '😀'], blockId: 'b' }, { supplier: 'Noto Sans' }, { supplier: '' }, { supplier: 'serif', style: 'italic', pageIndex: 3 });
add('designTextTruncated', { slot: 'header', elementId: 'e1', text: 'Capítulo', mode: 'clip' }, { mode: 'ellipsis-end', slot: 'footer' });

// Lines and words.
add('cjkLooseLine', { text: '「春」' });
add('hyphenationFallback', { locale: 'eu', used: 'es' });
add('raggedLine', { text: 'una línea', ratio: 3 }, { text: '  una línea \n', ratio: 2.25 }, { text: '\u00a0\u3000una línea\ufeff', ratio: 2.96 }, { text: '\u0085una\u0085', ratio: 0.04 });
const cell = { resourceId: 't1', part: 'cell', cell: { row: 1, col: 0 } };
const parts: Fields[] = [{ resourceId: 'fig', part: 'caption' }, { resourceId: 'fig', part: 'note', pageIndex: 1 }, cell, { ...cell, cell: undefined }, { resourceId: 'fig' }, { part: 'note' }, { resourceId: '', part: 'note' }];
add('numberOverflow', { text: '1234567890' }, ...parts);
add('stack', { edge: 'end', text: 'de', lines: ['a de', 'b de'] }, { edge: 'start' }, ...parts);
add('citationBreak', { text: '[12]', lines: ['a', '[12] b'] }, ...parts);
add('operatorBreak', { edge: 'end', text: '=', lines: ['a =', 'b'] }, { edge: 'start' }, ...parts);
add('wordTie', { text: 'p. 12', lines: ['p.', '12'] }, ...parts);
for (const kind of ['unbreakableWordOverflow', 'wordDividedByCharacter', 'wordDividedBySyllable', 'joiningScriptLetterSpacing']) add(kind, { text: 'المستشفيات' }, { text: '' });
add('hyphenLadder', { lines: 4, max: 2, text: ['a-', 'b-'] });
add('lastWordDivided', { word: 'árbo-les' });
add('dropCap', { reason: 'shortParagraph', text: 'Érase' }, { handling: 'reserve' }, { handling: 'skip' }, { handling: 'shrink' }, { handling: 'shrink', lines: 1 }, { handling: 'shrink', lines: 2 },
  { reason: 'split' }, { reason: 'joiningScript' }, { reason: 'verticalText' }, { reason: 'inBox' }, { reason: 'noLetter' });
const em = { text: 'かな', gapEm: 0.5, neededEm: 1 };
for (const kind of ['cjkMarksExceedLeading', 'rubyExceedsLeading', 'kuntenExceedsLeading']) add(kind, em, { gapEm: 0, neededEm: 0.62 });
add('arabicMarksExceedLeading', { text: 'كِتَابٌ', lineHeightEm: 1.5, neededEm: 2 }, { lineHeightEm: 2, neededEm: 2.13 });

// Listings, exercises, columns and floats.
add('codeOverflow', { mode: 'wrap', lines: 1 }, { lines: 3 }, { lang: 'rust' }, { lang: '' }, { mode: 'clip', lines: 2, lang: 'ts' }, { mode: 'shrink' }, { mode: 'shrink', scale: 0.8, lines: 2 }, { mode: 'shrink', scale: 0.855 });
for (const problem of ['missingItem', 'orphanItem', 'outOfOrder']) add('codeCallout', { problem, number: 3 }, { lang: 'python', sourceStart: 8 });
for (const problem of ['noList', 'mixedNumbering']) add('codeCallout', { problem }, { lang: '' }, { lang: 'sql' });
add('codeCallout', { problem: 'lineOutOfRange', line: 12 }, { lang: 'c' });
add('exerciseOverflow', { part: 'grid', overflowPt: 14, blockId: 'b' }, { part: 'area', overflowPt: 3.5 }, { number: '4.b' }, { number: '', ordinal: 0 }, { ordinal: 2, exerciseKind: 'crossword' }, { number: '7', ordinal: 2, exerciseKind: '' });
add('columnsTooNarrow', { columns: 4, widthPx: 71.5 }, { widthPx: 80 });
for (const kind of ['afterText', 'unplaced', 'openerFloat']) add(kind, {}, { resourceId: 'mapa' }, { resourceId: '' });
add('hereNotEmbedded', { resourceId: 'mapa' });
add('paragraphCitedInNote', { resourceId: 'mapa' });
add('tocGroupSplit', { title: 'Parte I', columns: 2 });
add('shortListSplit', { items: 1 }, { items: 3 });
for (const reason of ['moved', 'tooNarrow', 'verticalText', 'noContour', 'fewLines']) add('textWrap', { reason }, { resourceId: 'mapa' }, { box: 'aviso' });
add('textWrap', { reason: 'moved', resourceId: '' }, { resourceId: undefined, box: '' });
add('pictureBelowPrintSize', { resourceId: 'mapa', scale: 0.45, printWidthPx: 1000, widthPx: 450, pageWidthPx: 920 }, { scale: 0.505, widthPx: 505.5 });
add('emptyCaption', { resourceId: 'mapa', label: 'Figura 1' }, { label: '' });
for (const slot of ['header', 'footer', 'decoration']) add('folioMissing', { template: 'ficha', elementId: 'e1', slot, folio: false, side: 'recto', drawnOn: 4, siblings: 5 }, { folio: true, side: 'verso' });
add('resourceMoved', { resourceId: 'mapa', emptyPx: 300, emptyMm: 50.8 }, { emptyMm: 51 });
add('floatShrunk', { resourceId: 'mapa', scale: 0.7 }, { overflowPx: 12 }, { overflowPx: 0, scale: 0.333 }, { overflowPx: 3.7 });
for (const reason of ['tooFar', 'column', 'unsupported', 'notTaken']) add('floatPinMissed', { resourceId: 'mapa', reason }, { requestedPage: 9, pageIndex: 1 });
add('floatCropped', { resourceId: 'mapa', share: 0.12 }, { reason: 'row', share: 0.075 });

// Diagrams, formulas, conditions, glossary, article metadata.
const formats: Fields[] = [{ format: 'dot' }, { format: 'd2' }, { format: 'plantuml' }];
add('diagram', { resourceId: 'd1', problem: 'syntaxError' }, ...formats, { line: 3 }, { line: 3, text: 'A -->' }, { line: 0, text: '' }, { line: 3, text: 'año', format: 'dot', pageIndex: 0 }, { format: 'mermaid' });
add('diagram', { resourceId: 'd1', problem: 'typeUnsupported' }, { name: 'gantt' }, { name: 'neato', format: 'dot' });
for (const problem of ['styleIgnored', 'unknownClass', 'unknownTheme', 'staleHint']) add('diagram', { resourceId: 'd1', problem }, { name: 'ámbar' }, { name: '' });
add('diagram', { resourceId: 'd1', problem: 'chartDataMissing' });
add('diagram', { resourceId: 'd1', problem: 'scaled' }, { scale: 0.555 }, { scale: 0.5 });
for (const problem of ['hairline', 'textTooSmall']) add('diagram', { resourceId: 'd1', problem }, { sizePt: 0.18 }, { sizePt: 4 });
for (const problem of ['macroUnknown', 'mathmlUnsupported', 'mathmlElement']) {
  add('math', { problem, name: '\\foo' }, { name: undefined }, { text: 'x^2' }, { text: '' }, { text: 'a'.repeat(60) }, { text: 'ñ'.repeat(61) },
    // Lengths and cuts count UTF-16 units: 61 for the first (31 characters), 58 for the second.
    { text: `a${'𝑥'.repeat(30)}` }, { text: `${'∑'.repeat(20)}${'𝑥'.repeat(19)}` });
}
for (const problem of ['speechUnavailable', 'speechFallback', 'mathmlInvalid', 'mathmlContentOnly']) add('math', { problem, name: 'apply' }, { name: undefined }, { text: 'x', pageIndex: 0 });
for (const problem of ['unknownAxis', 'unknownValue', 'neverShown', 'strayOtherwise', 'variableUndefined', 'variableNoValue', 'unknownVariant', 'refToExcluded']) {
  add('condition', { problem, axis: 'nivel', value: 'básico', name: 'curso', sourceStart: 20, sourceEnd: 30 }, { text: 'nivel=básico' }, { text: '' }, { axis: '' }, { axis: undefined, value: undefined, name: undefined });
}
for (const problem of ['undefinedTerm', 'duplicateId', 'unreadable', 'noId', 'seeUnknown']) add('glossary', { problem, id: 'átomo' }, { target: 'núcleo', message: 'línea 2', sourceStart: 4 }, { id: undefined, message: '' });
for (const reason of ['narrow', 'long', 'full', 'vertical']) add('glossaryMarginUnplaced', { id: 'átomo', reason, handling: 'footnote' }, { handling: 'dropped', pageIndex: 1 });
add('glossaryUnmarkedUse', { id: 'átomo', text: 'Átomos' }, { sourceStart: 77, sourceEnd: 83 });
add('articleMetadata', { code: 'orcid', path: 'article.authors.1.orcid', message: 'the check digit fails' }, { value: '0000', sourceStart: 9 });

// Settings.
const setting = (path: string, value: string, used = '') => ({ path, value, used });
add('unknownNumberFormat', setting('orderedLists.levels[1].numberFormat', 'romano', 'arabic'));
add('fontFamilyStack', setting('bodyText.fontFamily', 'Georgia, serif', 'Georgia'));
add('configTypeMismatch', setting('diagrams.classes', 'object', 'array'), { value: 'string' }, { used: 'object', value: 'array' });
const closest: Fields[] = [{ suggestion: 'parecido' }, { suggestion: '' }];
add('unknownConfigKey', setting('headings.letterSpacng', 'letterSpacng'), ...closest);
add('headingDesignCut', { level: 1, where: 'page', overflowPx: 40, pageIndex: 0 }, { level: 2, where: 'column', overflowPx: 10.5, sourceStart: 100, sourceEnd: 120 });
// The value is a percentage when JavaScript's Number reads it.
const percents = ['120', '-3.5', ' 100 ', '1e2', '0x64', '+99', '.5', '99.', '', '   ', '120%', 'ancho', 'NaN', 'nan', 'inf', 'Infinity', '1_000', '1e999'];
for (const value of percents) add('sideColumnPercentClamped', setting('layout.sideColumnPercent', value, '90'));
add('columnCountClamped', setting('layout.columnCount', '12', '8'));
add('cjkGridClamped', setting('cjk.grid.charsPerLine', '60', '42'), { path: 'cjk.grid.linesPerPage' });
add('wrapUnsupported', setting('resourceTypes[0].defaultPlacement.wrap', 'both', 'none'));
add('contentInConfig', setting('headingStyles[3]', 'Los ríos de…'), { count: 1, chars: 55 }, { count: 3, chars: 1200, ownerId: 'apertura' }, { ownerId: '', count: 0 });
for (const kind of ['calloutStyleExtendsUnknown', 'templateExtendsUnknown', 'frameStyleUnknown', 'groupFrameUnknown', 'overflowTargetUnknown', 'frameAnchorUnknown']) add(kind, setting('/pageTemplates/3/x', 'parecida'), ...closest);
add('frameAnchorUnknown', setting('/pageTemplates/3/x', 'a → b → a'), { suggestion: 'c' });
add('labelStyleUnknown', setting('resources[2]', 'agua'), ...closest, { resourceId: 'mapa' });
for (const kind of ['calloutStyleExtendsCycle', 'templateExtendsCycle', 'frameChainLoop']) add(kind, setting('/pageTemplates/3/x', 'a → b → a'));
for (const kind of ['templateDuplicate', 'frameDuplicate', 'groupFrameTwice']) add(kind, setting('/pageTemplates/3/x', 'ficha'));
add('chapterStyleBookSetting', setting('chapterStyles[1].config.page.width', 'page.width'));
add('frameMinMax', setting('/pageTemplates/3/x', 'minHeight 50 mm is over maxHeight 40 mm', '50 mm'));

// Comic pages.
add('comicSplitSyntax', { message: 'unclosed “[”' });
add('comicSplitOverflow', { total: 120 }, { total: 100.5 });
add('comicPanelCount', { panels: 5, cells: 4 }, { panels: 3, cells: 6 }, { panels: 4, cells: 4 });
add('comicStrayText', { text: '¡Zas!' });
add('comicUnknownBalloonStyle', { style: 'grito' });
add('comicUnknownArt', { resourceId: 'viñeta' });
add('comicPanelLetterbox', { resourceId: 'viñeta', panel: 0 });
add('comicBalloonOverflow', { panel: 1, reasons: [], fallbacks: [] }, { reasons: ['face'] }, { reasons: ['face', 'outside'], pageIndex: 4 });
add('comicUnknownSpeaker', { speaker: 'Inés' });
for (const reason of ['unknownBox', 'textOverflow', 'strip', 'spread', 'flow']) add('comicPanelFrame', { reason, panel: 2 }, { style: 'nota', overflowMm: 1.5 }, { style: '', overflowMm: 3 });
add('comicAnchorOutsideSafeArea', { resourceId: 'viñeta', anchorId: 'boca' });

// Every case of the sources is in some sample: the kinds as the kind of a
// finding, the cases of the other switches as any word a finding holds.
const source = join(import.meta.dir, '../../../packages/postext/src');
const kinds = new Set(samples.map((s) => s.kind as string));
const words = new Set<string>();
const collect = (v: unknown): void => {
  if (typeof v === 'string') words.add(v);
  else if (v !== null && typeof v === 'object') Object.values(v).forEach(collect);
};
samples.forEach(collect);
const missing: string[] = [];
const check = (file: string, from: string, known: Set<string>): void => {
  const text = readFileSync(join(source, file), 'utf8');
  const start = text.indexOf(from);
  assert(start >= 0, `${file}: "${from}" is gone, update the check`);
  const cases = [...text.slice(start).matchAll(/\bcase '([^']+)'/g)].map((m) => m[1]!);
  assert(cases.length > 0, `${file}: no case found`);
  for (const c of cases) if (!known.has(c)) missing.push(`${file}: ${c}`);
};
check('pipeline/contentWarnings/formatWarning.ts', 'export function formatWarning(', kinds);
check('pipeline/contentWarnings/composedExtraWarnings.ts', 'export function composedExtraWarningText(', kinds);
check('pipeline/contentWarnings/diagramWarnings.ts', 'export function diagramWarningText(', words);
check('pipeline/contentWarnings/mathWarnings.ts', 'export function mathWarningText(', words);
check('conditions/warnings.ts', 'export function conditionWarningText(', words);
check('glossary/warnings.ts', 'export function glossaryWarningText(', words);
check('composed/reflowLog.ts', 'export function describeFitStep(', words);
if (missing.length > 0) {
  console.error(`No sample for:\n  ${missing.join('\n  ')}`);
  process.exit(1);
}

const lines = samples.map((sample) => {
  const finding = JSON.parse(JSON.stringify(sample));
  assert.deepEqual(finding, sample, 'a sample does not survive JSON');
  const text = formatWarning(finding);
  assert.equal(typeof text, 'string');
  return JSON.stringify({ finding, text });
});
assert.equal(new Set(lines).size, lines.length, 'a sample is written twice');
writeFileSync(join(import.meta.dir, 'wording.json'), `[\n${lines.join(',\n')}\n]\n`);
console.log(`${lines.length} samples, ${kinds.size} kinds`);
