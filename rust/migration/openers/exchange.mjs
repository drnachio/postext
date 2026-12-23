// The two flow files take the manuscript and config. The facsimile and
// IDML consume the same retained page tree as the reading formats.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

export async function exchange({ load, fixture, doc, face, scriptFace, bytes, dir, span, results, smoke, wordsOnly = false, fit = false, boldFace, flowConfig = doc.config }) {
  const word = await load('postext/word');
  const idml = await load('postext-idml');
  const { title, author, date, markdown, resources } = fixture;
  const docs = [doc];
  const common = {
    title, author, date, resources, resourceBytes: bytes,
    exportId: 'title-interchange-' + span, chapters: [{ id: 'body.md', title: '', markdown }],
  };
  const faces = [{ family: 'EB Garamond', weight: 400, style: 'normal', files: [face] }];
  if (scriptFace) faces.push({ family: scriptFace.family, weight: 400, style: 'normal', files: [scriptFace.data] });
  if (boldFace) faces.push({ family: 'EB Garamond', weight: 700, style: 'normal', files: [boldFace] });
  const fonts = await word.planWordFonts(faces);
  assert.equal(fonts.warnings?.length ?? 0, 0);
  const jobs = [
    ['book.idml', onWarning => idml.idmlDocument({
      docs, title, resources, images: 'embed', resourceBytes: bytes, onWarning,
    }).bytes],
    ['book.docx', onWarning => word.semanticDocx({ ...common, config: flowConfig, design: 'book', onWarning })],
    ['manuscript.docx', onWarning => word.semanticDocx({ ...common, config: flowConfig, design: 'plain', onWarning })],
    ['facsimile.docx', onWarning => word.facsimileDocx({ ...common, docs, onWarning })],
    ['embedded.docx', onWarning => word.facsimileDocx({ ...common, docs, fonts, onWarning })],
  ];
  for (const [file, run] of jobs) {
    if (fit ? file !== 'facsimile.docx' && file !== 'embedded.docx' :
        wordsOnly && (file === 'book.idml' || file === 'embedded.docx')) continue;
    const samples = [], warnings = [];
    const first = Buffer.from(await run(w => warnings.push(w.code)));
    writeFileSync(join(dir, file), first, { flag: 'wx' });
    for (let i = smoke ? 0 : -5; i < (smoke ? 1 : 101); i++) {
      const start = performance.now();
      const artifact = await run(() => {});
      const elapsed = performance.now() - start;
      if (i >= 0) samples.push(elapsed);
      assert(first.equals(artifact), 'non-deterministic ' + span + ' ' + file);
    }
    samples.sort((a, b) => a - b);
    results.push({ span, file, warnings, bytes: first.length, ...(smoke ? {} : {
      p50: samples[50], p95: samples[95], p99: samples[99],
    }) });
  }
}
