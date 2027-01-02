// Copy beside node_modules in an otherwise empty directory, outside the
// workspace. Run against the actual npm tarball, never a workspace symlink.
import assert from 'node:assert/strict';
import { isMainThread, parentPort, Worker } from 'node:worker_threads';
import { fileURLToPath } from 'node:url';
import { readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';

const root = realpathSync(fileURLToPath(new URL('./node_modules/postext', import.meta.url)));
assert.equal(root, join(realpathSync(fileURLToPath(new URL('.', import.meta.url))), 'node_modules', 'postext'));
assert.ok(realpathSync(fileURLToPath(import.meta.resolve('postext'))).startsWith(root));
globalThis.fetch = async () => { throw new Error('an installed offline engine cannot fetch dependencies'); };

if (!isMainThread) {
  // A real worker thread with the browser's message API, without a canvas,
  // a DOM, a font registry, or an explicitly supplied WASM module.
  globalThis.self = {
    addEventListener(type, listener) {
      assert.equal(type, 'message');
      parentPort.on('message', data => listener({ data }));
    },
    postMessage: (data, transfers) => parentPort.postMessage(data, transfers),
    close: () => parentPort.close(),
  };
  await import('postext/worker/entry');
} else {
  if (process.argv.includes('--all')) {
    assert.throws(() => import.meta.resolve('citeproc'), { code: 'ERR_MODULE_NOT_FOUND' });
    const { STYLES, LOCALES, createCiteprocEngine } = await import('postext-citeproc');
    const engine = createCiteprocEngine({ styles: STYLES, locales: LOCALES });
    const items = ['two', 'one'].map(id => ({ id, type: 'book', title: 'Book ' + id }));
    const clusters = items.map(({ id }) => ({ items: [{ id }] }));
    const p = engine.createProcessor({ style: 'ieee', locale: 'en-US', items });
    const { createCslProcessor } = await import('postext');
    const direct = createCslProcessor({ style: 'ieee', locale: 'en-US', items });
    assert.deepEqual(direct.cite(clusters), ['[1]', '[2]']);
    assert.deepEqual(p.cite(clusters), ['[1]', '[2]']);
    assert.deepEqual(direct.bibliography(), p.bibliography());
    assert.deepEqual([...p.citationNumbers()], [['two', 1], ['one', 2]]);
    assert.deepEqual(p.bibliography(['one']).entries.map(e => e.id), ['one']);
    const xml = createCiteprocEngine({ styles: { paper: STYLES.ieee }, locales: {
      'en-US': '<locale xml:lang="en-US"><terms><term name="and">plus</term></terms></locale>',
    } });
    const adapted = xml.createProcessor({ style: 'paper', locale: 'en', items });
    assert.equal(adapted.terms.and, 'plus');
    assert.deepEqual(adapted.cite(clusters), ['[1]', '[2]']);
    await import('postext-citeproc/register');
  }
  const { buildDocument, buildDocumentAsync, createLayoutTapes, createLayoutAhead, BuildCancelledError } = await import('postext');
  {
    const { registerCitationEngine, citationEngine } = await import('postext');
    const { renderToBrf, renderToPef, brailleToPef, brfOf } = await import('postext/braille');
    const original = citationEngine();
    const paper = { markdown: '---\nreferences:\n  - id: smith\n    type: book\n    title: Book\n---\nSee [@smith].\n\n:::bibliography{title=""}\n' };
    const settings = { citations: { style: 'ieee' } };
    const words = () => buildDocument(paper, settings).blocks.flatMap(b => b.lines.map(l => l.text)).join(' ');
    const initial = words();
    assert.match(initial, /See \[1\]/);
    for (const name of ['First', 'Second']) {
      registerCitationEngine({
        styles: () => [],
        createProcessor: () => ({
          kind: 'in-text', numeric: false,
          cite: clusters => clusters.map(() => '(' + name + ')'),
          citationNumbers: () => new Map(),
          bibliography: () => ({
            entries: [{ id: 'smith', html: '<i>' + name + '</i> edition' }],
            labelColumn: false, hangingIndent: true, entrySpacing: 0,
          }),
        }),
      });
      const supplied = words();
      assert.ok(supplied.includes('See (' + name + ').') && supplied.includes(name + ' edition'), supplied);
      const options = {
        chapters: [{ id: 'A & B', markdown: paper.markdown }, { id: 'two', markdown: 'Again [@smith].' }],
        config: settings, braille: { grade: 1, cellsPerLine: 30, linesPerPage: 10 },
      };
      const cells = await renderToBrf(options);
      const upper = name.toUpperCase();
      assert.equal(cells.title, 'A & B');
      assert.ok(cells.brf.includes(upper + ' EDITION') && cells.brf.includes('AGAIN'), cells.brf);
      assert.ok(cells.brf.split(upper).length >= 4, cells.brf);
      assert.equal(brfOf(cells.pages), cells.brf);
      const pef = { identifier: 'Book & 2', date: '2026-12-30', duplex: true };
      const direct = await renderToPef(options, pef);
      assert.deepEqual(direct, {
        pef: brailleToPef(cells, pef), pageCount: cells.pages.length, title: cells.title,
        lang: cells.lang, warnings: cells.warnings, settings: cells.settings,
      });
      assert.match(direct.pef, /Book &amp; 2/);
    }
    registerCitationEngine(original);
    assert.equal(words(), initial);
  }
  // The transcriber must see resolved names, glossary forms and article
  // numbers across the whole book, even without print pagination (#2808).
  {
    const { renderToBrf, renderToPef, brailleToPef } = await import('postext/braille');
    async function book(parts, extra) {
      const options = {
        chapters: parts.map((markdown, i) => ({ id: String(i), markdown })),
        braille: { grade: 1 }, lang: 'en', ...extra,
      };
      const cells = await renderToBrf(options);
      assert.equal((await renderToPef(options)).pef, brailleToPef(cells));
      return cells.brf;
    }
    const headings = await book(['# Alone\n\n## Lamp {#s0}\n\nSee :ref{id="s1"}.\n\n## Wick {#s1}\n\nSee :ref{id="s0"}.']);
    assert.ok(headings.includes(',SEE ,WICK4') && headings.includes(',SEE ,LAMP4'), headings);
    const jump = await book(['# One\n\nSee :ref{id="rest" style=page}.', '# The rest {#rest}\n\nDone.']);
    assert.ok(jump.includes(',SEE ,THE REST4'), jump);
    const glossary = await book([
      '# Files\n\n:::terms\npdfua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\n  description: Tagged files.\n:::\n\nCheck :gls{pdfua}.',
      '# Letters\n\nHere :gls{pdfua} returns.',
    ]);
    assert.ok(glossary.includes(',HERE ,,PDF_/UA RETURNS4'), glossary);
    const article = await book([
      '---\narticle:\n  type: research-article\n---\n\n# Methods\n\nSee :ref{id="fig-a"}.\n\n::resource{id="fig-a"}',
      '# Results\n\nSee :ref{id="fig-b"}.\n\n::resource{id="fig-b"}',
    ], {
      config: { resourceTypes: [{
        id: 'figure', name: 'Figure', namePlural: 'Figures', shortLabel: 'Fig.', captionPrefix: 'Figure',
        numberingTemplate: '{h1}.{n}', resetOn: 'h1', counterFormat: 'decimal',
      }] },
      resources: ['a', 'b'].map(id => ({
        id: 'fig-' + id, typeId: 'figure', kind: 'svg', caption: 'The lamp',
        createdAt: 0, updatedAt: 0, svg: { fileId: 'art', width: 300, height: 120 },
      })),
    });
    for (const n of ['A', 'B']) {
      assert.ok(article.includes(',SEE ,FIG4 #' + n + '4\r\n'), article);
      assert.ok(article.includes(',FIGURE #' + n + '3 '), article);
    }
  }
  const content = { markdown: '# In process\n\nA sentence with *emphasis* and 日本語.\n\nA second paragraph.' };
  const doc = buildDocument(content);
  assert.equal(doc.pages.length, 1);
  assert.equal(doc.blocks[0].lines[0].text, 'In process');
  // Coverage metadata can describe a font that the host draws without
  // supplying its bytes to the engine. A separate bundled face still has
  // its own diagnostics, including a stable link to the affected block.
  {
    const { registerFontCoverage, forgetFontCoverage } = await import('postext');
    const config = {
      header: { elements: [] }, footer: { elements: [] }, bodyText: { fontFamily: 'EB Garamond' },
      headings: { fontFamily: 'Subset Sans' }, symbolFont: 'Simbolos',
    };
    const source = { markdown: '# Box A ∪ ℵ\n\nLead 🔅 here.' };
    const read = options => buildDocument(source, config, undefined, options);
    const warnings = d => (d.contentWarnings ?? []).filter(w =>
      ['glyphFallback', 'glyphFallbackAt', 'fontFallback'].includes(w.kind));
    const before = warnings(read());
    const ascii = [[0x20, 0x7e]];
    try {
      assert.ok(registerFontCoverage('Other Face', 400, 'normal', ascii));
      assert.deepEqual(warnings(read()), before);
      assert.ok(registerFontCoverage('Subset Sans', 400, 'normal', ascii));
      assert.ok(registerFontCoverage('Simbolos', 400, 'normal', [...ascii, [0x222a, 0x222a]]));
      const doc = read();
      const mixed = warnings(doc);
      const places = mixed.filter(w => w.kind === 'glyphFallbackAt');
      assert.deepEqual(places.map(w => [w.family, w.characters.join(''), w.supplier, w.blockId]), [
        ['Subset Sans', '∪', 'Simbolos', doc.blocks[0].id],
        ['Subset Sans', 'ℵ', undefined, doc.blocks[0].id],
        ['EB Garamond', '🔅', undefined, doc.blocks[1].id],
      ]);
      assert.deepEqual(mixed.filter(w => w.kind === 'glyphFallback').map(w => w.characters), [['ℵ'], ['🔅']]);
      assert.deepEqual(warnings(read({ fontSet: null })), mixed);
      const missing = warnings(read({ fontSet: [] }));
      assert.ok(missing.some(w => w.family === 'Subset Sans'));
      assert.ok(missing.every(w => w.kind === 'fontFallback' && w.reason === 'missing'));
      assert.deepEqual(warnings(read({ warnings: false })), []);
      const quiet = { ...config, debug: { warnings: { missingFont: false } } };
      assert.deepEqual(warnings(buildDocument(source, quiet, undefined, { fontSet: [] })), []);
    } finally {
      forgetFontCoverage(['Other Face', 'Subset Sans', 'Simbolos']);
    }
    assert.deepEqual(warnings(read()), before);
  }
  const lines = doc => doc.blocks.flatMap(b => b.lines.map(l => [l.text, l.bbox, l.baseline]));
  {
    // Reuse measurements without sharing the caller's mutable pages.
    const { createMeasurementCache, clearMeasurementCache } = await import('postext');
    const cache = createMeasurementCache();
    const text = { markdown: 'A short sentence with a few words. '.repeat(8).trim() };
    const settings = { bodyText: { fontSize: { value: 9, unit: 'pt' } } };
    const measured = () => buildDocument(text, settings, cache);
    const first = measured();
    const expected = lines(first);
    first.blocks[0].lines[0].text = 'overwritten';
    assert.deepEqual(lines(measured()), expected);
    text.markdown += ' An edit.';
    const edited = lines(measured());
    assert.notDeepEqual(edited, expected);
    assert.deepEqual(edited, lines(buildDocument(text, settings)));
    settings.bodyText.fontSize.value = 16;
    const larger = lines(measured());
    assert.notDeepEqual(larger, edited);
    assert.deepEqual(larger, lines(buildDocument(text, structuredClone(settings))));
    clearMeasurementCache();
    assert.deepEqual(lines(measured()), larger);
  }
  {
    const { measureBlock, measureRichBlock } = await import('postext');
    const font = '400 16px "EB Garamond"';
    const sample = 'Every well-known truth deserves a second reading. The long-awaited follow-up included cross-references.';
    const opts = { textAlign: 'justify', optimal: true, hyphenate: true, maxStretchRatio: 2.5, minShrinkRatio: 0.6 };
    const natural = measureBlock(sample, font, 112, 20, opts);
    assert.deepEqual(natural.breaks, { path: 'plain', at: [4, 12, 20, 25, 32, 39, 42] });
    assert.deepEqual(natural.lines[0].segments.map(s => s.text), ['Every', ' ', 'well-', 'known']);
    assert.equal(natural.totalHeight, 140);
    const replay = measureBlock(sample, font, 112, 20, { ...opts, keepBreaks: natural.breaks });
    assert.deepEqual(replay, natural);
    const rich = measureRichBlock([
      { text: 'Brief words. ', bold: true, italic: false },
      { text: 'The train left Paris.', bold: false, italic: false },
    ], font, '700 16px "EB Garamond"', 'italic ' + font, 'italic 700 16px "EB Garamond"', 112, 20, opts);
    assert.equal(rich.lines[0].segments[0].bold, true);
    assert.equal(rich.breaks.path, 'rich');
    const family = ['400 16px', '700 20px', 'italic 400 12px', 'italic 700 14px'].map(f => f + ' "EB Garamond"');
    const words = family.map((_, i) => ({ text: i ? ' M' : 'M', bold: !!(i & 1), italic: !!(i & 2) }));
    const widths = faces => measureRichBlock(words, ...faces, 300, 24, opts).lines[0].segments
      .filter(s => s.text === 'M').map(s => Math.round(s.width * 1000));
    assert.deepEqual(widths(family), [14416, 18340, 11892, 13832]);
    assert.deepEqual(widths(family.map(() => font)), [14416, 14416, 14416, 14416]);
    const manual = 'One two\u2028three four';
    const split = measureBlock(manual, font, 400, 20, opts);
    assert.deepEqual(split.lines.map(l => l.text), ['One two', 'three four']);
    assert.deepEqual(measureBlock(manual, font, 400, 20, { ...opts, keepBreaks: split.breaks }), split);
    assert.equal(measureBlock('*literal*', font, 400, 20).lines[0].text, '*literal*');
    assert.equal(measureBlock('    ', font, 400, 20).lines.length, 0);
    assert.deepEqual(measureBlock(sample, font, 112, 20, opts), natural);
  }
  {
    const { loadWordLists, wordListBreaks, wordListNotices } = await import('postext');
    await loadWordLists();
    assert.deepEqual(wordListBreaks('📖ทุกๆคน។ພາສາລາວ'), [6, 9, 13]);
    assert.deepEqual(Object.keys(wordListNotices()).sort(), ['khmer', 'lao', 'myanmar', 'thai']);
  }
  {
    const { HYPHENATION_LOCALES, hyphenateText, hyphenateByDictionary, setHyphenationRules, hyphenationLanguageLimits } = await import('postext');
    assert.match(readFileSync(join(root, 'dist/LANGUAGE_NOTICES.txt'), 'utf8'), /hyphenation patterns and word lists/);
    const passage = '📖 extraordinary internacionalización Ελληνικά programación';
    assert.ok(HYPHENATION_LOCALES.length >= 54);
    for (const locale of HYPHENATION_LOCALES) {
      assert.ok(hyphenationLanguageLimits(locale).leftMin > 0);
      assert.equal(hyphenateByDictionary(passage, locale).replaceAll('\u00ad', ''), passage);
    }
    // Standalone measurements follow the last document, including a
    // left-aligned one and an edition that clears the previous rules.
    const sample = { markdown: 'Hola.' };
    buildDocument(sample, { locale: 'en-us' });
    assert.equal(hyphenateText('puerta'), 'puerta');
    buildDocument(sample, { locale: 'es', bodyText: { textAlign: 'left' } });
    assert.equal(hyphenateText('puerta'), 'puer\u00adta');
    buildDocument(sample, { locale: 'es', bodyText: { hyphenation: { exceptions: ['puerta'] } } });
    assert.equal(hyphenateText('puerta'), 'puerta');
    buildDocument(sample, { locale: 'es' });
    assert.equal(hyphenateText('puerta'), 'puer\u00adta');
    buildDocument(sample, { locale: 'en-us' });
    const references = '---\nreferences:\n  - id: grid\n    type: book\n    title: The grid\n    author:\n      - family: Lupton\n---\n\nLook it up [@grid].';
    const name = hyphenateText('Lupton');
    assert.match(name, /\u00ad/);
    buildDocument({ markdown: references }, { locale: 'en-us', citations: { hyphenateNames: false } });
    assert.equal(hyphenateText('Lupton'), 'Lupton');
    buildDocument(sample, { locale: 'en-us' });
    assert.equal(hyphenateText('Lupton'), name);
    const original = hyphenateByDictionary('extraordinary', 'en-us');
    assert.ok(original.includes('\u00ad'));
    setHyphenationRules({ exceptions: ['extraordinary'] });
    assert.equal(hyphenateText('extraordinary', 'en-us'), 'extraordinary');
    assert.equal(hyphenateByDictionary('extraordinary', 'en-us'), original);
    setHyphenationRules();
    assert.equal(hyphenateText('extraordinary', 'en-us'), original);
  }
  // The host has neither a DOM nor a canvas. Read styles from the
  // composition. Rebuilding the matching grid here used to require both.
  {
    const markdown = ':::exercise{type=match}\nJoin.\n\n- cat -> gato\n- dog -> perro\n:::\n';
    const match = buildDocument({ markdown });
    assert.equal(match.exercises[0].slots.length, 2);
    assert.equal(match.exercises[0].grids.length, 1);
    assert.equal(match.exercises[0].key, 'cat – gato · dog – perro');
    assert.ok(match.config.calloutStyles.some(s => s.id === '__postext-ex-exercise-frame'));
  }
  // No measurement stub here. Use the shipped font and collect every
  // overflow page, including a jump over an unrelated chapter. A cut
  // through a paragraph must not drop or duplicate a word.
  {
    const { buildBundle } = await import('postext/bundle');
    const px = value => ({ value, unit: 'px' });
    const placement = { anchor: { to: 'trim', edge: 'top-left' }, offset: { x: px(50), y: px(50) } };
    const first = { name: 'article', placement, flow: true, width: px(600), height: px(120),
      overflow: { continueIn: 'page:late#ending' } };
    const last = { name: 'ending', placement, width: px(600), height: px(1300) };
    const config = {
      page: { sizePreset: 'custom', width: px(1200), height: px(1700), dpi: 96 },
      pageTemplates: [{ id: 'first', frames: [first] }, { id: 'last', frames: [last] }],
      layout: { layoutType: 'single' },
      bodyText: { fontFamily: 'EB Garamond', fontSize: px(32), lineHeight: px(40), textAlign: 'left',
        hyphenation: { enabled: false }, firstLineIndent: px(0) },
    };
    const words = Array.from({ length: 900 }, (_, i) => `w${i}`);
    const story = `Before 🌍.\n\n::::page{template=first}\n${words.join(' ')} :anchor{#end} after[^b]\n::::\n\n[^b]: The note.`;
    const files = [story, 'Something else.', '::::page{template=last id=late}\n::::\n'];
    const docs = buildBundle({ chapters: files.map(markdown => ({ markdown })), config });
    const [sender, , receiver] = docs;
    assert.equal(sender.pendingJumps.length, 1);
    const [footnote] = sender.pendingJumps[0].footnotes;
    assert.equal(footnote.number, '1');
    assert.equal(footnote.def.footnoteDef, 'b');
    assert.equal(footnote.def.sourceStart, story.indexOf('The note.'));
    assert.ok(receiver.pages.length > 1);
    const text = docs.flatMap(d => d.pages.flatMap(p => p.floats ?? []))
      .filter(b => b.type === 'paragraph').flatMap(b => b.lines.map(l => l.text)).join(' ');
    assert.deepEqual(text.match(/\bw\d+\b/g), words);
    const anchor = receiver.anchors.find(a => a.id === 'end');
    assert.equal(anchor.chapter, 0);
    assert.ok(anchor.pageIndex > 0);
    const note = receiver.blocks.find(b => b.footnoteNote === 'b');
    assert.equal(note.sourceChapter, 0);
    assert.equal(note.sourceStart, story.indexOf('The note.'));
    assert.ok(note.lines[0].text.includes('The note.'));
  }
  // A single diagram and the figure in a book must come from the same
  // drawing and font metrics, even when a stale nudge or a size check fires.
  const { renderDiagramFor, diagramFencesOf } = await import('postext');
  for (const [format, source] of [
    ['mermaid', 'flowchart LR\nA[First] --> B[Second]\n B --> C[Third]\n C --> D[More]\n D --> E[Even more of the drawing]'],
    ['dot', 'digraph { a -> b }'], ['d2', 'first -> second'],
    ['plantuml', '@startuml\nAlice -> Bob: Hello\n@enduml'],
    ['mermaid', 'not a chart'],
  ]) {
    const markdown = 'Before.\n\n```' + format + ' {#fig:login caption="Sign in" nudge="Gone:1,1"}\n' + source + '\n```\n\nAfter.';
    const config = { layout: { layoutType: 'double' } };
    const book = buildDocument({ markdown }, config);
    const figure = book.pages.flatMap(p => [...p.columns.flatMap(c => c.blocks), ...p.floats ?? []])
      .find(b => b.resourceBlock?.kind === 'diagram').resourceBlock;
    const input = diagramFencesOf(markdown, config)[0];
    const preview = renderDiagramFor(input, config);
    const problems = book.contentWarnings.filter(w => w.kind === 'diagram').map(w => w.problem).sort();
    assert.deepEqual(preview.problems.map(w => w.problem).sort(), problems);
    assert.equal(preview.failed, source === 'not a chart');
    if (preview.failed) {
      assert.equal(preview.render.warnings[0].kind, 'diagramSyntaxError');
    } else {
      assert.equal(preview.scale, figure.score.diagram.scale);
      assert.ok(Math.abs(preview.widthPx - figure.bodyRect.width) < 1e-6);
      assert.ok(Math.abs(preview.heightPx - figure.bodyRect.height) < 1e-6);
      assert.deepEqual(preview.render.drawing, figure.score.systems[0].system);
      assert.deepEqual(preview.render.nodes, figure.score.diagram.nodes);
      assert.equal(renderDiagramFor(input, config, { fit: 'natural' }).scale, 1);
    }
  }
  // The public readers also work without any font or document state.
  {
    const { parseDiagram, parseMermaid } = await import('postext');
    const flow = 'flowchart LR\nA[Repeated] --> B[Repeated]';
    assert.deepEqual(parseDiagram(flow), parseMermaid(flow));
    assert.deepEqual(parseMermaid('\nsankey-beta'), { ok: false, error: 'unsupported', type: 'sankey-beta', line: 2 });
    for (const [format, source] of [
      ['mermaid', flow], ['d2', 'a -> b'], ['dot', 'digraph { a -> b }'], ['plantuml', '@startuml\nAlice -> Bob: Hi\n@enduml'],
    ]) {
      assert.equal(parseDiagram(source, format).ok, true, format);
      assert.deepEqual(parseDiagram('  ', format), { ok: false, error: 'empty' }, format);
    }
  }
  // The synchronous public renderer accepts arbitrary host metrics.
  // They may call back into Postext and must not poison another measure.
  {
    const { renderDiagram, clearDiagramCache, resolveDiagramsConfig } = await import('postext');
    const book = { dpi: 96, bodyFamily: 'EB Garamond', bodySizePx: 16, monoFamily: 'Mono', textHex: '#123456', inkHex: '#123456' };
    const opts = { book, width: 260, diagrams: resolveDiagramsConfig(undefined, undefined) };
    const source = 'flowchart LR\nA[Repeated] --> B[Repeated]\nclick A "#start" "Return"';
    const render = measure => renderDiagram(source, 'mermaid', { ...opts, measure });
    const direct = render();
    assert.equal(direct.nodes[0].link, '#start');
    assert.ok(direct.drawing.items.some(i => i.type === 'text' && i.text === 'Repeated'));
    let seen = 0;
    const narrow = text => {
      if (text === 'Repeated') {
        seen++;
        assert.equal(renderDiagram('digraph { z -> x }', 'dot', opts).kind, 'flowchart');
      }
      return text.length * 4;
    };
    const one = render(narrow);
    assert.equal(render(narrow), one);
    assert.equal(seen, 1);
    assert.ok(render(text => text.length * 12).drawing.widthPx > one.drawing.widthPx);
    assert.throws(() => render(() => NaN), RangeError);
    clearDiagramCache();
    assert.deepEqual(render(narrow), one);
    assert.equal(seen, 2);
    assert.deepEqual(render(), direct);
  }
  const writing = { markdown: 'Hi 👋  ', editing: true };
  const page = buildDocument(writing);
  assert.equal(page.editing, true);
  assert.equal(page.blocks[0].lines[0].hangingSpaces.count, 2);
  assert.deepEqual(Array.from(page.blocks[0].sourceMap), [0, 1, 2, 3, 4, 5, 6]);
  assert.ok(!buildDocument({ markdown: writing.markdown }).blocks[0].lines[0].hangingSpaces);
  // The forecast must never apply a source shift to a document still
  // being painted. Check both shifted and newly rendered pages.
  const prose = 'Café and honey from the hives. '.repeat(5);
  for (const n of [3, 60]) {
    const markdown = Array.from({ length: n }, () => prose.trim()).join('\n\n');
    const config = { layout: { layoutType: 'single' } };
    const source = { markdown, editing: true };
    const before = buildDocument(source, config);
    const original = JSON.stringify(before);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    const start = markdown.indexOf('honey');
    const edit = text => ahead.edit(before, markdown, { start, end: start, text });
    assert.equal(edit('').document, before);
    for (const key of ['s', '\n\n', '\\\n']) {
      const prediction = edit(key);
      assert.equal(prediction.refused, undefined);
      if (n === 3 && key.includes('\n')) assert.ok(!prediction.whole);
      const next = markdown.slice(0, start) + key + markdown.slice(start);
      assert.equal(prediction.markdown, next);
      assert.deepEqual(prediction.document, buildDocument({ ...source, markdown: next }, config));
      assert.equal(JSON.stringify(before), original);
    }
    assert.equal(edit('\r').refused, 'edit');
  }
  const passes = [];
  const asyncDoc = await buildDocumentAsync(content, undefined, undefined, { onPass: p => passes.push(p) });
  assert.deepEqual(lines(asyncDoc), lines(doc));
  assert.equal(passes.at(-1).pages, 1);
  assert.throws(() => buildDocument(content, undefined, undefined, { shouldCancel: () => true }), BuildCancelledError);
  const tapes = createLayoutTapes();
  const after = { markdown: content.markdown.replace('sentence', 'line') };
  buildDocument(content, undefined, undefined, { tapes });
  const edited = buildDocument(after, undefined, undefined, { tapes });
  assert.deepEqual(lines(edited), lines(buildDocument(after)));
  assert.notDeepEqual(lines(edited), lines(doc));

  const edition = buildDocument(after, undefined, undefined, { tapes, editionLocale: '  ko  ', warnings: false });
  assert.equal(edition.editionLocale, 'ko');
  assert.deepEqual(edition.contentWarnings, []);
  const loose = buildDocument(after, undefined, undefined, { tapes });
  assert.ok(!('editionLocale' in loose));
  assert.equal(edition.editionLocale, 'ko');
  assert.deepEqual(loose.config, edition.config);

  const { createLayoutWorker, packagedLayoutModule, packagedLayoutId } = await import('postext/worker');
  assert.match(packagedLayoutId, /^[0-9a-f]{16}$/);
  const sessionWasm = await packagedLayoutModule();
  assert.ok(sessionWasm instanceof WebAssembly.Module);
  assert.equal(sessionWasm, await packagedLayoutModule());
  // A publication download must not own or replace the live editor.
  {
    const { SessionLibrary } = await import('postext/session');
    const active = (await SessionLibrary.fromPackage()).session();
    const other = (await SessionLibrary.fromPackage()).session();
    const detached = (await SessionLibrary.fromWasm(sessionWasm)).session();
    const text = '# Chapter\n\nFirst light.';
    try {
      assert.equal(active.capabilities().writersPending, true);
      assert.deepEqual(active.capabilities().formats, []);
      active.bundledFonts();
      // The offline document session owns the font metrics. Drawing a
      // label neither loads the writers nor requires a canvas.
      assert.equal(active.capabilities().scoreSystem, true);
      assert.equal(active.capabilities().diagramRender, true);
      const label = new TextEncoder().encode('<svg viewBox="0 0 100 30"><text font-size="8" text-anchor="middle" x="0" y="12">4</text></svg>');
      const options = { width: 200, textFont: 'Open Sans', items: true };
      const fitted = active.request('scoreSystem', options, label);
      assert.equal(fitted.items.length, 1);
      assert.equal(fitted.items[0].text, '4');
      assert.ok(Math.abs(fitted.items[0].sizePx - 16 * 1024 / 1171) < 1e-8);
      assert.ok(Math.abs(fitted.left + 4) < 1e-8);
      assert.equal(active.capabilities().writersPending, true);
      active.open(text);
      active.compose();
      const start = text.indexOf('First');
      const edit = active.edit({ chapter: 0, start, end: start + 5, text: 'Northern' });
      const tree = active.documentTree();
      assert.equal(edit.revision, active.revision);
      assert.throws(() => active.export('pdf'), error => error.code === 'unsupported');
      assert.throws(() => active.request('scholarlyFigures'), error => error.code === 'unsupported');
      assert.throws(() => active.request('scholarlyRecord', { format: 'bits' }), error => error.code === 'unsupported');
      for (const op of ['wordScores', 'wordMap', 'wordDocument', 'wordPrepare', 'wordPreview', 'wordFinish']) {
        assert.throws(() => active.request(op), error => error.code === 'unsupported');
      }
      await assert.rejects(active.loadWriters(new Uint8Array([0, 1, 2])), WebAssembly.CompileError);
      await assert.rejects(active.loadWriters(sessionWasm), error => error.code === 'version');
      assert.equal(active.capabilities().writersPending, true);
      assert.deepEqual(active.documentTree(), tree);
      const { jatsDocument, bitsDocument } = await import('postext/jats');
      const source = { config: {}, chapters: [{ id: 'key', markdown: '# Aurora\n\nNorthern lights.' }] };
      const [article, book] = await Promise.all([
        jatsDocument(source), bitsDocument({ ...source, title: 'Winter' }),
        active.loadWriters(), other.loadWriters(), active.loadWriters(),
      ]);
      assert.match(article.xml, /<article-title>Aurora<\/article-title>/);
      assert.match(book.xml, /<book-title>Winter<\/book-title>/);
      assert.match(book.xml, /Northern lights/);
      const word = await import('postext/word');
      assert.match(word.SEMANTIC_ENGINE, /^postext-native-word-semantic\//);
      const chapters = [{ id: 'editor://desk/../📘', markdown: '# Aurora\n\nNorthern **lights**.' }];
      for (const design of ['book', 'plain']) {
        const options = { config: {}, chapters, design, date: '2026-03-08T10:12:34.125Z' };
        const [file, { map }] = await Promise.all([word.semanticDocx(options), word.semanticExportMap(options)]);
        assert.equal(map.engine, word.SEMANTIC_ENGINE);
        assert.equal(map.chapters[0].id, chapters[0].id);
        assert.equal(map.createdAt, options.date);
        assert.equal(word.isExportedDocx(file), true);
        const returned = word.applyDocxEdits(file, { chapters });
        assert.equal(returned.changed, false);
        assert.deepEqual(returned.edits, []);
        assert.equal(returned.chapters[0].markdown, chapters[0].markdown);
      }
      const formats = active.capabilities().formats;
      assert.equal(active.capabilities().epubReport, true);
      assert.deepEqual(other.capabilities().formats, formats);
      assert.equal(detached.capabilities().writersPending, true);
      const expected = ['html', 'html-flow', 'jats', 'bits', 'svg', 'pdf', 'brf', 'pef', 'epub', 'epub-fixed',
        'scorm', 'docx', 'docx-semantic', 'docx-facsimile', 'idml', 'png', 'jpeg', 'webp'];
      for (const format of expected) {
        assert.ok(formats.includes(format), format);
        const bytes = active.export(format);
        assert.ok(bytes instanceof Uint8Array && bytes.length > 10, format);
        if (format.startsWith('epub')) assert.equal(active.epubReport().totalBytes, bytes.length);
        else assert.equal(active.epubReport(), null);
        if (format === 'html-flow') assert.match(new TextDecoder().decode(bytes), /Northern/);
        if (format === 'pdf') assert.equal(Buffer.from(bytes).toString('ascii', 0, 5), '%PDF-');
      }
      assert.equal(active.revision, edit.revision);
      assert.deepEqual(active.documentTree(), tree);
      assert.equal(new TextDecoder().decode(active.source(0)), text.replace('First', 'Northern'));
      // A host can also transfer the compiled module to an offline worker.
      const bytes = readFileSync(join(root, 'dist/knuthPlass/wasm/postext-writers.wasm'));
      await detached.loadWriters(await WebAssembly.compile(bytes));
      assert.deepEqual(detached.capabilities().formats, formats);
    } finally {
      detached.close();
      other.close();
      active.close();
    }
  }
  const thread = new Worker(new URL(import.meta.url));
  const timeout = setTimeout(() => { throw new Error('the installed worker did not answer'); }, 30000);
  const worker = {
    addEventListener(event, listener) {
      thread.on(event, event === 'message' ? data => listener({ data }) : listener);
    },
    postMessage: (...args) => thread.postMessage(...args),
    terminate: () => thread.terminate(),
  };
  const api = createLayoutWorker({ worker });
  const stats = [];
  const options = { onStats: report => stats.push(report) };
  try {
    assert.deepEqual(lines(await api.build(content, undefined, { tapesKey: 'chapter', ...options })), lines(doc));
    assert.deepEqual(lines(await api.build(after, undefined, { tapesKey: 'chapter', ...options })), lines(edited));
    assert.ok(stats[1].reflow);
    const typed = await api.build(writing, undefined, { tapesKey: 'chapter', ...options });
    assert.equal(typed.editing, true);
    assert.deepEqual(typed.blocks[0].lines[0].hangingSpaces, page.blocks[0].lines[0].hangingSpaces);
    const { checkPrinting, checkPublicationFonts } = await import('./package-print.mjs');
    await checkPrinting(api, content, doc, lines);
    const more = await api.build({ ...writing, markdown: writing.markdown + ' ' }, undefined, { tapesKey: 'chapter', ...options });
    assert.equal(more.blocks[0].lines[0].hangingSpaces.count, 3);
    assert.ok(stats.at(-1).reflow);
    const ref = await api.useEngine('typescript');
    assert.equal(ref.engine, 'native');
    assert.match(ref.reason, /checkout/);
    await api.warm(after, undefined, { cacheKey: 'chapter', ...options });
    assert.deepEqual(lines(await api.build(after, undefined, { cacheKey: 'chapter', ...options })), lines(edited));
    assert.equal(stats.at(-1).cached, true);
    assert.ok(stats.length >= 4 && stats.every(r => r.engine === 'native' && !r.engineReason));
    await assert.rejects(api.useEngine('native', { sessionWasm, packagedId: 'stale' }), /stale/);
    // The public client accepts engine bytes, sends the module on its own
    // port and keeps the following build behind the change of engine.
    const bytes = Uint8Array.from(readFileSync(join(root, 'dist/knuthPlass/wasm/postext.wasm')));
    const loading = api.useEngine('native', { sessionWasm: bytes.buffer, packagedId: packagedLayoutId });
    bytes.fill(0);
    const following = api.build(content, undefined, options);
    assert.deepEqual(await loading, { engine: 'native' });
    assert.deepEqual(lines(await following), lines(doc));
    for (const raw of ['/session.wasm', new ArrayBuffer(4)]) {
      const result = new Promise(resolve => thread.once('message', resolve));
      thread.postMessage({ kind: 'useEngine', id: -1, engine: 'native', sessionWasm: raw });
      const refused = await result;
      assert.equal(refused.kind, 'error');
      assert.match(refused.message, /expected a compiled layout module/);
    }
    assert.deepEqual(await api.useEngine('native', { sessionWasm, packagedId: packagedLayoutId }), { engine: 'native' });
    if (process.argv[2]) {
      // Register Open Sans under both an unknown and an embedded family.
      for (const family of ['Offline test face', 'EB Garamond']) {
        const isBundled = family === 'EB Garamond';
        const settings = { bodyText: { fontFamily: family } };
        const paragraph = { markdown: 'The quick brown fox jumps over the lazy dog.' };
        const fallback = await api.build(paragraph, settings, { cacheKey: 'face', ...options });
        assert.equal(!!stats.at(-1).missingFonts?.includes(family), !isBundled);
        const buffer = Uint8Array.from(readFileSync(process.argv[2])).buffer;
        await api.registerFonts([{ family, weight: '400', style: 'normal', buffer }]);
        await checkPublicationFonts(api, family, paragraph, settings, new Uint8Array(readFileSync(process.argv[2])));
        const loaded = await api.build(paragraph, settings, { cacheKey: 'face', ...options });
        assert.ok(!stats.at(-1).missingFonts?.includes(family));
        assert.notDeepEqual(lines(loaded), lines(fallback));
        await api.unregisterFonts([family]);
        assert.deepEqual(lines(await api.build(paragraph, settings, { cacheKey: 'face', ...options })), lines(fallback));
      }
    }
    // Bad modules must fail explicitly. The worker must settle the request
    // and still serve the next build from the previous engine.
    await assert.rejects(api.useEngine('native', { sessionWasm: new Uint8Array([0]).buffer }));
    assert.deepEqual(lines(await api.build(content, undefined, options)), lines(doc));
    assert.equal(stats.at(-1).engine, 'native');
  } finally {
    clearTimeout(timeout);
    api.dispose();
  }
  console.log('installed package: sync, async, cancellation, edit, worker, cache, failure recovery and no reference switch passed');
}
