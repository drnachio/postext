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

  const western = { markdown: '# Afterword\n\nSee the map.', continuation: {
    pageIndexOffset: 6, pageNumbering: { format: 'lower-roman', startAt: 7 },
  } };
  const continued = await api.printPdf({ source: { content: western }, document: true });
  assert.equal(continued.document.pages[0].pageLabel, 'vii');
  const id = 'book:file/../1';
  const picture = { id: 'map', typeId: 'figure', kind: 'svg', altText: 'A green field',
    svg: { fileId: id, width: 20, height: 20 }, createdAt: 0, updatedAt: 0 };
  const source = {
    chapters: [{ id: 'one', title: 'The park', markdown: '# The park\n\nKeep assets/0 in the prose. See :ref{id="map"}.' },
      { id: 'two', title: 'The river', markdown: '# The river\n\nOur route.' }],
    resources: [picture],
  };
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
