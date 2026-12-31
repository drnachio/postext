// Called between two edits in the installed worker, outside the checkout.
import assert from 'node:assert/strict';

export async function checkPrinting(api, content, doc, lines) {
  const request = { source: { content }, document: true };
  const cancel = new AbortController();
  cancel.abort();
  await assert.rejects(api.printPdf(request, { signal: cancel.signal }), { name: 'AbortError' });
  const queued = new AbortController();
  const completed = [];
  const chapter = api.printPdf(request, { onComposed: p => completed.push(p) });
  const stopped = api.printPdf(request, { signal: queued.signal });
  queued.abort();
  await assert.rejects(stopped, { name: 'AbortError' });
  const proof = await chapter;
  assert.equal(proof.pages, doc.pages.length);
  assert.equal(completed.length, 1);
  assert.equal(completed[0].pages, proof.pages);
  assert.equal(completed[0].blocks, completed[0].totalBlocks);
  assert.deepEqual(lines(proof.document), lines(doc));
  assert.equal(Buffer.from(proof.bytes.subarray(0, 5)).toString(), '%PDF-');
  assert.match(Buffer.from(proof.bytes.slice(-22)).toString(), /%%EOF\s*$/);
  const conflict = { ...request, pdf: { conformance: ['unknown'] } };
  const declared = await api.printPdf(conflict);
  assert.ok(declared.exportDiagnostics.some(d => d.code === 'pdfConformanceConflict' && /unknown/i.test(d.message)));
  const config = { pdfGeneration: { archive: { onConflict: 'error' } } };
  await assert.rejects(api.printPdf({ ...conflict, config }), /unknown/i);

  await checkHtml(api, lines);

  const western = { markdown: '# Afterword\n\nSee the map.', continuation: {
    pageIndexOffset: 6, pageNumbering: { format: 'lower-roman', startAt: 7 },
  } };
  const continued = await api.printPdf({ source: { content: western }, document: true, checks: 'office',
    config: { page: { margins: { top: { value: 2, unit: 'mm' } } },
      print: { preflight: { minOfficeMargin: { value: 45, unit: 'mm' } } } } });
  assert.equal(continued.checks.pageIndexOffset, 6);
  assert.deepEqual(continued.checks.pageNumbers, continued.document.pages.map(p => p.pageNumberValue));
  assert.ok(continued.checks.issues.some(i => i.kind === 'officeMargin' && i.pageIndex === 6), JSON.stringify(continued.checks));
  assert.equal(continued.document.pages[0].pageLabel, 'vii');
  const id = 'book:file/../1';
  const picture = { id: 'map', typeId: 'figure', kind: 'svg', altText: 'A green field',
    svg: { fileId: id, width: 20, height: 20 }, createdAt: 0, updatedAt: 0 };
  const source = {
    chapters: [{ id: 'one', title: 'The park', markdown: '# The park\n\nKeep assets/0 in the prose. See :ref{id="map"}.' },
      { id: 'two', title: 'The river', markdown: '# The river\n\nOur route.' }],
    resources: [picture],
  };
  // A deliberately wrong declaration for a one-pixel image. The report
  // must use the original opaque ID even when no page tree is requested.
  const pixel = Uint8Array.from(Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGP4DwABAQEAsTj2FAAAAABJRU5ErkJggg==', 'base64'));
  const bitmap = { id: 'map', typeId: 'figure', kind: 'bitmap', altText: 'A dot', createdAt: 0, updatedAt: 0,
    bitmap: { fileId: id, format: 'png', width: 600, height: 400 }, placement: { position: 'here' } };
  const checked = await api.printPdf({ source: { chapters: [{ id: 'one', markdown: '::resource{id="map"}' }], resources: [bitmap] },
    resourceBytes: new Map([[id, pixel]]), checks: 'press' });
  assert.ok(!checked.document && !checked.readDocument);
  const mismatch = checked.checks.issues.find(i => i.kind === 'declaredPixelsMismatch');
  assert.equal(mismatch?.fileId, id, JSON.stringify(checked.checks));
  assert.equal(mismatch.resourceId, 'map');
  assert.deepEqual(mismatch.actual, { width: 1, height: 1 });

  const logo = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20">'
    + '<rect width="20" height="20" fill="#abc" data-spot="Vendor &amp; proof"/></svg>');
  const drawing = await api.printPdf({ source: { content: { markdown: '::resource{id="map"}', resources: [picture] } },
    resourceBytes: new Map([[id, logo]]), checks: 'cmyk' });
  assert.deepEqual(drawing.checks.issues.find(i => i.kind === 'spotInks')?.inks, ['Vendor & proof']);
  const undefinedInk = drawing.checks.issues.find(i => i.kind === 'spotInkUndefined');
  assert.equal(undefinedInk?.fileId, id);
  assert.equal(undefinedInk.resourceId, 'map');
  assert.equal(drawing.document, undefined);

  const deferred = await api.printPdf({ ...request, document: 'deferred' });
  assert.equal(deferred.document, undefined);
  const missing = await api.printPdf({ source });
  const held = deferred.readDocument();
  assert.equal(held, deferred.readDocument());
  assert.deepEqual(lines(held), lines(doc));
  assert.equal(missing.document, undefined);
  assert.ok(missing.exportDiagnostics.some(w => w.code === 'missingImage'), JSON.stringify(missing.exportDiagnostics));
  const unavailable = missing.exportDiagnostics.find(w => w.code === 'missingImage');
  assert.equal(unavailable.details?.fileId, id);
  assert.ok(unavailable.message.includes(id));
  const svg = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#087539"/></svg>');
  await checkIdml(api, source, id, svg);
  const book = await api.printPdf({ source, resourceBytes: new Map([[id, svg]]), document: true,
    pdf: { conformance: ['pdfua-1'] }, metadata: { title: 'A walk', language: 'en' } });
  assert.ok(book.pages >= 2);
  assert.equal(book.pages, book.document.pages.length);
  assert.ok(!book.exportDiagnostics.some(w => w.code === 'missingImage'), JSON.stringify(book.exportDiagnostics));
  assert.ok(Buffer.from(book.bytes).includes(Buffer.from('/StructTreeRoot')));
  const printed = JSON.stringify(book.document.pages);
  assert.ok(printed.includes(JSON.stringify({ fileId: id }).slice(1, -1)));
  assert.doesNotMatch(printed, /"fileId":"assets\//);
  assert.ok(lines(book.document).some(([line]) => line.includes('assets/0')));
  const master = 'print:../$&.pdf';
  const fallback = await api.printPdf({
    source: { ...source, resources: [{ ...picture, svg: { ...picture.svg, pdfFileId: master } }] },
    resourceBytes: new Map([[id, svg], [master, new TextEncoder().encode('%PDF-truncated')]]), document: true,
  });
  const warning = fallback.exportDiagnostics.find(w => w.code === 'printMasterUnreadable');
  assert.equal(warning?.details?.fileId, master, JSON.stringify(fallback.exportDiagnostics));
  assert.ok(warning.message.includes(id) && warning.message.includes(master), warning.message);
  assert.doesNotMatch(JSON.stringify(fallback.document.pages), /"(pdfF|f)ileId":"assets\//);
  assert.equal(picture.svg.fileId, id);
  assert.ok(svg.length);

  for (const format of ['epub', 'epub-fixed']) {
    const input = {
      source, format, cover: svg, resourceBytes: new Map([[id, svg]]),
      metadata: { title: 'The walk', language: 'en', identifier: 'urn:book:park' },
    };
    const absent = await api.publish({ source, format });
    assert.ok(absent.exportDiagnostics.some(w => w.code === 'missingImage' && w.details?.fileId === id));
    await assert.rejects(api.publish(input, { signal: cancel.signal }), { name: 'AbortError' });
    await assert.rejects(api.publish({ ...input, cover: Uint8Array.of(0) }), /cover/i);
    const events = [];
    const file = await api.publish(input, { onComposed: p => events.push(p) });
    assert.equal(file.document, undefined);
    assert.deepEqual(events.map(p => p.pages), [file.pages]);
    assert.ok(file.pages >= 2);
    assert.equal(file.epubReport.totalBytes, file.bytes.length);
    assert.ok(file.epubReport.byKind.image > svg.length);
    assert.ok(file.epubReport.heaviest.length);
    assert.ok(Buffer.from(file.bytes).includes('OEBPS/images/cover.svg'));
    assert.ok(!JSON.stringify(file.exportDiagnostics).includes('assets/'));
    assert.ok(svg.length);

    // A printed jacket needs the page count. It must be possible to use
    // this same worker while the book waits for the image.
    const { cover, ...ready } = input;
    const calls = [];
    const prepared = await api.publish(ready, {
      provideCover: async ({ pages, firstPage }) => {
        calls.push(pages);
        const first = firstPage();
        assert.equal(first, firstPage());
        assert.equal(first.pages.length, 1);
        assert.equal(first.pages[0].pageLabel, book.document.pages[0].pageLabel);
        assert.equal(JSON.stringify(first.pages).includes('assets/1'), false);
        const jacket = await api.build({ markdown: '# Printed jacket' });
        assert.equal(jacket.pages.length, 1);
        return { bytes: cover };
      },
    });
    assert.deepEqual(calls, [file.pages]);
    assert.deepEqual(prepared.bytes, file.bytes);
    assert.deepEqual(prepared.epubReport, file.epubReport);
    const painted = await api.publish(ready, { provideCover: async () => ({ bytes: cover, showsFirstPage: true }) });
    assert.ok(Buffer.from(painted.bytes).includes('OEBPS/images/cover.svg'));
    assert.equal(Buffer.from(painted.bytes).includes('/cover.xhtml'), format === 'epub');
    assert.equal(painted.epubReport.totalBytes, painted.bytes.length);
    assert.deepEqual(painted.bytes, (await api.publish({ ...input, coverShowsFirstPage: true })).bytes);
    await assert.rejects(api.publish(input, { provideCover: async () => ({ bytes: svg }) }), /cover/i);
    await assert.rejects(api.publish(ready, { provideCover: async () => { throw new Error('paint failed'); } }), /paint failed/);
    const stop = new AbortController();
    await assert.rejects(api.publish(ready, {
      signal: stop.signal,
      provideCover: async () => { stop.abort(); return { bytes: cover }; },
    }), { name: 'AbortError' });
    const bare = await api.publish(ready, { provideCover: async () => undefined });
    assert.deepEqual(bare.bytes, (await api.publish(ready)).bytes);
    assert.ok(cover.length);
  }

  for (const version of ['1.2', '2004']) {
    for (const layout of ['fixed', 'reflowable']) {
      const input = {
        source, format: 'scorm', metadata: { title: 'The walk', language: 'en' },
        scorm: { version, layout, items: [{ title: 'Unit', children: [{ title: 'River', doc: 1 }] }] },
      };
      const course = await api.publish(input);
      const zip = Buffer.from(course.bytes);
      assert.ok(zip.includes('imsmanifest.xml'));
      assert.ok(zip.includes(version === '1.2' ? 'imscp_rootv1p1p2.xsd' : 'imsss_v1p0.xsd'));
      assert.equal(zip.includes('content/text/chapter-001.xhtml'), layout === 'reflowable');
      assert.ok(!zip.includes('content/text/chapter-002.xhtml'));
      assert.equal(course.epubReport, undefined);
      assert.ok(!course.exportDiagnostics.some(w => w.code === 'missingImage'));
      await assert.rejects(api.publish({ ...input, scorm: { ...input.scorm, items: [] } }), /selection/i);
    }
  }

  const archived = {
    source: { content: western }, config: { pdfGeneration: { archive: { attach: ['source', 'config', 'data'] } } },
    pdf: { conformance: ['pdfa-3u'], archiveSources: {
      markdown: [{ name: '07-original.md', text: 'Original Markdown' }], config: { locale: 'en' },
      resources: [{ id: 'list', kind: 'table', table: { model: { rows: [[{ content: 'a,b' }]] } } }],
    } },
  };
  const attached = await api.printPdf(archived);
  const bytes = Buffer.from(attached.bytes);
  for (const name of ['07-original.md', 'postext.config.json', 'list.csv']) assert.ok(bytes.includes(name), name);
  assert.ok(!bytes.includes('document.md'));
  const empty = await api.printPdf({ ...archived, pdf: { ...archived.pdf, archiveSources: {} } });
  assert.equal(empty.exportDiagnostics.find(d => d.code === 'pdfaAttachmentMissing')?.details?.value, 'source, config, data');
  await assert.rejects(api.printPdf({ ...archived, pdf: { archiveSources: { markdown: [1] } } }), /archiveSources/);
}

// Permissions belong to a publication, never to the editor's registry.
export async function checkPublicationFonts(api, family, content, config, bytes) {
  const request = { source: { content }, config, format: 'epub' };
  const shared = { ...request, redistributableFamilies: [family] };
  const withheld = await api.publish(request);
  assert.ok(withheld.exportDiagnostics.some(d => d.code === 'font-withheld' && d.message.includes(family)));
  assert.equal(withheld.epubReport.byKind.font, 0);
  const granted = await api.publish(shared);
  assert.ok(granted.epubReport.byKind.font > 0);
  const replacement = { family, weight: 400, style: 'normal', bytes };
  const replaced = await api.publish({ ...shared, replacements: [replacement] });
  assert.deepEqual(replaced.bytes, granted.bytes);
  const idml = { ...request, format: 'idml', embedFonts: true };
  const privateFile = await api.publish(idml);
  // Default page furniture may legitimately use a bundled face. Test
  // the exact host file and its permission across all three jobs.
  const offered = f => Buffer.from(f.bytes).equals(Buffer.from(bytes));
  const otherFaces = file => file.companions.filter(f => !offered(f)).map(f => f.name);
  assert.ok(!privateFile.companions.some(offered));
  assert.ok(privateFile.exportDiagnostics.some(w =>
    w.code === 'idml.font.restricted' && w.details?.family === family), JSON.stringify(privateFile.exportDiagnostics));
  const openFile = await api.publish({ ...idml, redistributableFamilies: [family] });
  const docFont = openFile.companions.find(offered);
  assert.ok(docFont, JSON.stringify(openFile.exportDiagnostics));
  assert.equal(docFont.bytes.length, docFont.size);
  assert.ok(docFont.name.startsWith('Document fonts/'));
  assert.deepEqual(otherFaces(openFile), otherFaces(privateFile));
  const restrictedAgain = await api.publish(idml);
  assert.ok(!restrictedAgain.companions.some(offered));
  assert.deepEqual(otherFaces(restrictedAgain), otherFaces(privateFile));
  const standIn = 'Public substitute';
  const privateBook = { ...request, config: { ...config, customFonts: [{ name: family, variants: [], redistributable: false, fallback: standIn }] } };
  const usingStandIn = await api.publish({
    ...privateBook, redistributableFamilies: [standIn], replacements: [{ ...replacement, standIn }],
  });
  assert.ok(usingStandIn.epubReport.byKind.font > 0, JSON.stringify({ family, warnings: [...usingStandIn.diagnostics, ...usingStandIn.exportDiagnostics] }));
  assert.ok(usingStandIn.diagnostics.some(w => w.code === 'fontStandIn' && w.details?.family === family));
  await assert.rejects(api.publish({ ...request, replacements: [{ ...replacement, standIn }] }), /Undeclared/);
  await assert.rejects(api.publish({ ...shared, replacements: [{ ...replacement, bytes: Uint8Array.of(8) }] }));
  assert.deepEqual((await api.publish(request)).bytes, withheld.bytes);
  assert.ok(bytes.length);
}

async function checkHtml(api, lines) {
  const book = {
    source: { chapters: [{ id: 'one', title: 'Topic',
      markdown: ':::when{paper}\nPAPERONLY\n:::\n\n:::when{screen}\nSCREENONLY\n:::\n' }] },
    metadata: { title: 'My book', language: 'en' },
    config: { conditions: {
      axes: { edition: { values: ['paper', 'screen'], labels: { paper: 'On paper', screen: 'On screen' } } },
      active: 'paper', variants: { paper: { edition: 'paper' }, screen: { edition: 'screen' } },
    } },
  };
  const page = await api.publish({ ...book, format: 'html', document: true });
  assert.match(Buffer.from(page.bytes).toString(), /PAPERONLY/);
  assert.doesNotMatch(Buffer.from(page.bytes).toString(), /SCREENONLY|pt-versions-data/);
  assert.ok(lines(page.document).some(([t]) => t.includes('PAPERONLY')));
  const sequence = { ...book, versions: ['screen', 'paper'] };
  for (const format of ['html', 'html-flow']) {
    const progress = [];
    const site = await api.publish({ ...sequence, format, document: 'deferred', html: { sideBySide: true } },
      { onComposed: p => progress.push(p) });
    assert.equal(progress.length, 2);
    assert.equal(site.pages, progress[0].pages);
    assert.equal(site.document, undefined);
    const [main, alternate] = Buffer.from(site.bytes).toString().split('<template data-pt-version="paper">');
    assert.match(main, /SCREENONLY/);
    assert.doesNotMatch(main, /PAPERONLY/);
    assert.match(alternate, /PAPERONLY/);
    assert.match(alternate, /"initial":"screen"/);
    if (format === 'html') assert.match(main, /data-mode="multi"/);
    const text = lines(site.readDocument()).map(([t]) => t).join(' ');
    assert.match(text, /SCREENONLY/);
    assert.doesNotMatch(text, /PAPERONLY/);
  }
  await assert.rejects(api.publish({ ...book, format: 'html', versions: ['screen', 'missing'] }), /htmlVersions/);
  await assert.rejects(api.publish({ ...book, format: 'html' }, { provideCover: async () => undefined }), /cover/i);
  assert.deepEqual((await api.publish({ ...book, format: 'html' })).bytes, page.bytes);
}

async function checkIdml(api, source, id, svg) {
  const request = { source, format: 'idml', resourceBytes: new Map([[id, svg]]), conditions: 'all' };
  const linked = await api.publish({ ...request, idml: { images: 'link', originals: true }, document: true });
  assert.equal(linked.companions.length, 1, JSON.stringify(linked.exportDiagnostics));
  const [file] = linked.companions;
  assert.match(file.name, /^Links\/[^/\\]+\.svg$/);
  assert.equal(file.mime, 'image/svg+xml');
  assert.equal(file.size, svg.length);
  assert.deepEqual(file.bytes, svg);
  assert.ok(linked.exportDiagnostics.some(w => w.code === 'image.svg' && w.details?.fileId === id));
  assert.equal(linked.document.pages.length, linked.pages);
  assert.ok(Buffer.from(linked.bytes).includes('designmap.xml'));
  const embedded = await api.publish({ ...request, idml: { images: 'embed', text: 'frames', lineBreaks: 'reflow' } });
  assert.deepEqual(embedded.companions, []);
  const missing = await api.publish({ format: 'idml', source });
  const absent = missing.exportDiagnostics.find(w => w.code === 'image.missing');
  assert.equal(absent?.details?.fileId, id);
  assert.ok(absent.message.includes(id) && !absent.message.includes('assets/'));
  await assert.rejects(api.publish({ ...request, conditions: 'unknown' }), /idmlConditions/);
  await assert.rejects(api.publish({ ...request, idml: { images: 'unknown' } }), /images/);
  await assert.rejects(api.publish(request, { provideCover: async () => undefined }), /cover/i);
  assert.equal(svg.length, file.size);
}
