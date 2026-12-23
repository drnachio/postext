// The standard binding transcript runs in WASM, a browser and worker,
// the Node addon and Python. No extra font files or network requests.
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';

export function designCases(cases, data) {
  const element = (id, content) => ({
    kind: 'text', id, content, fontFamily: 'EB Garamond', inlineMarks: true,
    placement: { anchor: { to: 'page', edge: 'top-left' } }, overflow: 'wrap',
  });
  const title = 'OCEAN', words = 'Water moves **around** the world';
  const config = {
    headingStyles: [{ id: 'blue', hidden: true, header: {
      elements: [element('title', title), element('words', words)],
    } }],
    footer: { elements: [] },
  };
  const page = { op: 'pageDesign', page: 0, glyphs: true, revision: 0 };
  const review = { op: 'contentInConfig', revision: 0 };
  data.designTitle = '# Ocean {style=blue}';
  data.designEdit = 'Rain';
  cases['section-design'] = [
    [{ op: 'contentInConfig', config }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'open', config }, 'designTitle'], [{ op: 'compose' }], [page], [review],
    [{ op: 'page', page: 0, glyphs: true, designs: true }],
    [{ op: 'edit', chapter: 0, start: 2, end: 7, unit: 'utf8', revision: 0 }, 'designEdit'],
    [page], [review], [{ ...page, revision: 1 }], [{ ...review, revision: 1 }],
  ];
  data.designPart = ':::toc{levels="1"}\n\n:::part{title="An island" number="IV"}\n:::\n\n# Coast\n\nSand.';
  const book = { header: { elements: [] }, footer: { elements: [] },
    layout: { layoutType: 'single' }, parts: { breakBefore: { parity: 'any' } } };
  cases['part-design'] = [
    [{ op: 'font', family: 'EB Garamond' }, 'face'], [{ op: 'open', config: book }, 'designPart'],
    [{ op: 'compose' }], [page], [{ ...page, page: 1 }],
  ];
  const roles = ['all', 'opener', 'blank', 'body', 'island', 'plate'];
  const slots = { ...book, header: { elements: roles.map(pages => ({
    ...element(pages, pages), pages,
  })) } };
  data.designFlow = 'First.\n\n# Second\n\nText.';
  data.designBody = 'River';
  cases['role-flow'] = [
    [{ op: 'font', family: 'EB Garamond' }, 'face'], [{ op: 'open', config: slots }, 'designFlow'],
    [{ op: 'compose' }], [page], [{ ...page, page: 1 }], [{ ...page, page: 2 }],
    [{ op: 'edit', chapter: 0, start: 8, end: 16, unit: 'utf8', revision: 0 }, 'designBody'],
    [{ ...page, revision: 1 }],
  ];
  const template = role => ({ id: role, role, frames: [
    { name: 'text', width: { value: 160, unit: 'pt' }, height: { value: 100, unit: 'pt' } },
  ] });
  const sheets = ['island', 'plate'];
  data.designSheets = sheets.map(id => `::::page{template=${id}}\n:::frame{slot=text}\nInside.\n:::\n::::`).join('\n\n');
  cases['role-template'] = [
    [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'open', config: { ...slots, pageTemplates: sheets.map(template) } }, 'designSheets'],
    [{ op: 'compose' }], [page], [{ ...page, page: 1 }],
  ];
  data.designLamp = readFileSync(new URL('../../../packages/postext-idml/corpus/pictures/lamp.png',import.meta.url));
  data.designPhoto = 'Dawn.\n\n::resource{id="lamp"}\n\nDusk.';
  for (const area of ['content', 'trim', 'bleed']) {
    const key = 'photo-' + area;
    data[key] = JSON.stringify({ id: 'book', name: 'Light', version: 2, locale: 'en', configVersion: 29,
      chapters: [{ file: 'sample.md', title: 'Light' }],
      resources: [{ id: 'lamp', kind: 'bitmap', typeId: 'figure', altText: 'Dawn lamp',
        caption: 'Light.', note: 'Museum.', placement: { plate: area },
        bitmap: { fileId: 'lamp.png', format: 'png', width: 200, height: 240 } }],
      config: { ...slots, page: { cutLines: { enabled: true, bleed: { value: 3, unit: 'mm' } } } },
    });
    cases[key] = [
      [{ op: 'font', family: 'EB Garamond' }, 'face'],
      [{ op: 'file', name: 'preset.json' }, key],
      [{ op: 'file', name: 'lamp.png' }, 'designLamp'],
      [{ op: 'file', name: 'sample.md' }, 'designPhoto'],
      [{ op: 'open', kind: 'project' }], [{ op: 'compose' }],
      [page], [{ ...page, page: 1 }], [{ op: 'page', page: 1, designs: true }],
      [{ op: 'edit', chapter: 0, start: 0, end: 4, unit: 'utf8', revision: 0 }, 'designBody'],
      [{ ...page, page: 1, revision: 1 }],
    ];
  }
  data.reviewBook = JSON.stringify({
    id: 'media', name: 'Media', version: 1, configVersion: 29, markdown: 'body.md', locale: 'es',
    resources: [{ id: 'clip', typeId: 'figure', kind: 'video', caption: 'Luz.', placement: { position: 'top' },
      video: { source: 'youtube', url: 'https://vimeo.com/12' } }],
    config: book,
  });
  data.reviewText = 'Luz :ref{id=clip}.';
  data.reviewEdit = 'Café 🦉';
  const limit = JSON.parse(readFileSync(new URL('../openers/callout-warning.json', import.meta.url)));
  data.overlongBox = limit.markdown;
  data.splitBox = limit.insert;
  const atBox = limit.markdown.indexOf('Three.');
  const notices = { op: 'contentNotices', revision: 0 };
  cases['callout-overflow'] = [
    [{ op: 'capabilities' }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'open', config: limit.config, locale: 'en' }, 'overlongBox'], [{ op: 'compose' }], [notices],
    [{ op: 'diagnostic', revision: 0, index: 0 }], [{ op: 'preflight', includeContent: true }],
    [{ op: 'edit', chapter: 0, start: atBox, end: atBox, unit: 'utf16', revision: 0 }, 'splitBox'],
    [notices], [{ ...notices, revision: 1 }], [{ op: 'diagnostics' }],
  ];
  const inspectMedia = { op: 'mediaNotices', revision: 0 };
  cases['first-mention'] = [
    [{ op: 'capabilities' }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'file', name: 'preset.json' }, 'reviewBook'], [{ op: 'file', name: 'body.md' }, 'reviewText'],
    [{ op: 'open', kind: 'project' }], [{ op: 'compose' }], [inspectMedia],
    [{ op: 'edit', chapter: 0, start: 0, end: 3, unit: 'utf8', revision: 0 }, 'reviewEdit'],
    [inspectMedia], [{ ...inspectMedia, revision: 1 }],
  ];
  data.literalText = 'Luz\n\n:::zona\n::figure{x}';
  const inspectMarkup = { op: 'markupNotices', revision: 0 };
  cases['literal-directives'] = [
    [{ op: 'capabilities' }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'open', config: book }, 'literalText'], [{ op: 'compose' }], [inspectMarkup],
    [{ op: 'edit', chapter: 0, start: 0, end: 3, unit: 'utf8', revision: 0 }, 'reviewEdit'],
    [inspectMarkup], [{ ...inspectMarkup, revision: 1 }],
  ];
  data.bundleText = 'Luz.\n\n::resource{id="clip"}';
  data.bundleClips = JSON.stringify({
    ...JSON.parse(data.reviewBook),
    resources: [{
      id: 'clip', typeId: 'figure', kind: 'video', caption: 'Luz.', placement: { position: 'here' },
      file: 'movie.mp4', poster: 'still.png', width: 90, height: 45,
      video: { source: 'file', url: 'https://example.org/movie.mp4',
        poster: { fileId: 'stale.png', width: 20, height: 400 } },
    }],
  });
  data.bundlePicture = JSON.stringify({
    ...JSON.parse(data.reviewBook),
    resources: [{ id: 'clip', typeId: 'figure', kind: 'bitmap', file: 'required.png' }],
  });
  const strictProject = { op: 'open', kind: 'project', bundleMedia: true };
  cases['bundle-media'] = [
    [{ op: 'capabilities' }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'file', name: 'preset.json' }, 'bundlePicture'], [{ op: 'file', name: 'body.md' }, 'bundleText'],
    [strictProject], [{ op: 'file', name: 'preset.json' }, 'bundleClips'],
    [strictProject], [{ op: 'compose' }], [{ op: 'diagnostics' }], [inspectMedia],
  ];
  const video = { op: 'video', page: 0, fragment: 1, revision: 0 };
  cases['video-art'] = [
    [{ op: 'capabilities' }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'file', name: 'body.md' }, 'bundleText'], [{ op: 'file', name: 'preset.json' }, 'bundleClips'],
    [strictProject], [{ op: 'compose' }], [{ ...video, fragment: 0 }], [video],
    [{ op: 'edit', chapter: 0, start: 0, end: 3, unit: 'utf8', revision: 0 }, 'reviewEdit'],
    [video], [{ ...video, revision: 1 }], [{ ...video, revision: 1, fragment: 999 }],
  ];
  return output => {
    const box = output['callout-overflow'];
    assert.equal(box[0].calloutOverflow && box[0].contentNotices, true);
    assert.equal(box[4][0].kind, 'gfmConverted');
    assert.equal(box[4][0].resourceId, 'gfm-table-f8ff80642b');
    const { line: boxLine, ...placement } = box[5];
    assert.equal(boxLine, null);
    assert.equal(placement.code, 'calloutOverflow');
    assert.deepEqual([placement.page, placement.columnIndex, placement.overflowPx], [1, 0, 4]);
    assert.deepEqual(box[6].content, [placement]);
    assert.equal(box[8].failure, 'stale-revision');
    assert.equal(box[9][0].source.start.utf16, box[4][0].source.start.utf16 + limit.insert.length);
    assert.deepEqual(box[10], []);
    const artwork = output['video-art'];
    assert.equal(artwork[0].videoArtwork, true);
    assert.equal(artwork[6], null);
    assert.equal(artwork[7].qr.text, 'https://example.org/movie.mp4');
    assert.equal(artwork[7].qr.rows.length, artwork[7].qr.size);
    assert.equal(artwork[7].playMark.shape, 'circle');
    assert.equal(artwork[9].failure, 'stale-revision');
    assert.deepEqual(artwork[10], artwork[7]);
    assert.equal(artwork[11].failure, 'invalid-position');
    const bundle = output['bundle-media'];
    assert.equal(bundle[0].bundleMedia, true);
    assert.equal(bundle[4].failure, 'resource');
    assert.deepEqual(bundle[8].filter(d => d.code.startsWith('bundle-')).map(d => d.code),
      ['bundle-video', 'bundle-poster']);
    assert.deepEqual(bundle[9].map(d => d.kind), ['videoWithoutPoster']);
    const literal = output['literal-directives'];
    assert.equal(literal[0].markupNotices, true);
    assert.equal(literal[6].failure, 'stale-revision');
    for (const [i, utf8, utf16] of [[4, 5, 5], [7, 12, 9]]) {
      const at = n => ({ utf8: utf8 + n, utf16: utf16 + n });
      assert.deepEqual(literal[i], [
        { kind: 'unknownDirective', name: 'zona', page: 0, source: { chapter: 0, start: at(0), end: at(7) } },
        { kind: 'malformedEmbed', name: 'figure', page: 0, source: { chapter: 0, start: at(8), end: at(19) } },
      ]);
    }
    const media = output['first-mention'];
    assert.equal(media[0].mediaNotices, true);
    assert.equal(media[8].failure, 'stale-revision');
    for (const [i, utf8, utf16] of [[6, 4, 4], [9, 11, 8]]) {
      const common = { resourceId: 'clip', page: 0, source: {
        chapter: 0, start: { utf8, utf16 }, end: { utf8: utf8 + 13, utf16: utf16 + 13 },
      } };
      assert.deepEqual(media[i], [
        { ...common, kind: 'videoWithoutPoster' },
        { ...common, kind: 'videoUrlInvalid', url: 'https://vimeo.com/12' },
      ]);
    }
    assert.equal(output['role-template'][4].plate, undefined);
    for (const area of ['content', 'trim', 'bleed']) {
      const row = output['photo-' + area];
      assert.equal(row[5].pages, 2);
      assert.equal(row[6].plate, undefined);
      const { plate, role, running } = row[7];
      const sheet = row[8];
      assert.equal(role, area === 'content' ? 'body' : 'plate');
      assert.deepEqual(running.map(e => e.id), role === 'plate' ? ['plate'] : ['all', 'body']);
      assert.deepEqual(sheet.design, row[7]);
      assert.deepEqual(plate, row[10].plate);
      assert.equal(plate.area, area);
      const f = sheet.fragments[plate.fragment];
      assert.deepEqual(plate.frame, f.bounds);
      assert.deepEqual(plate.image, f.object);
      assert.equal(plate.image.alt, 'Dawn lamp');
      if (area === 'content') {
        assert.equal(plate.band, null);
        assert.equal(plate.image.crop, null);
      } else {
        assert.deepEqual(plate.band.color, [255, 255, 255, 255]);
        assert.deepEqual(plate.image.bounds, sheet[area]);
        assert.ok(plate.image.crop && plate.scale > 1);
      }
    }
    const section = output['section-design'];
    assert.equal(section[0][0].ownerId, 'blue');
    assert.deepEqual(section[0], section[5]);
    assert.deepEqual(section[4], section[6].design);
    assert.equal(section[4].role, 'opener');
    assert.equal(section[10].role, 'opener');
    assert.deepEqual(section[4].running.map(e => e.content.kind), ['heading', 'paragraph']);
    const { text, spans } = section[4].running[1].content;
    const mark = spans.find(s => s.bold);
    assert.equal(text.slice(mark.start, mark.end), 'around');
    assert.equal(section[8].failure, 'stale-revision');
    assert.equal(section[9].failure, 'stale-revision');
    assert.equal(section[10].hidden[0].title, 'Rain');
    assert.ok(section[10].running.every(e => e.content === null));
    assert.deepEqual(section[11], section[5]);
    const part = output['part-design'];
    assert.ok(part[3].contents.length);
    assert.equal(part[4].part.number, 'IV');
    assert.ok(part[4].partBand.text.includes('An island'));
    assert.equal(part[4].role, 'part');
    const flow = output['role-flow'], fixed = output['role-template'];
    assert.equal(flow[6].pages, 1);
    for (const [sheet, role] of [[flow[3], 'body'], [flow[4], 'blank'], [flow[5], 'opener'],
      [flow[7], 'body'], [fixed[3], 'island'], [fixed[4], 'plate']]) {
      assert.equal(sheet.role, role);
      const shown = role === 'plate' ? [role] : ['all', role];
      assert.deepEqual(sheet.running.map(el => el.id), shown);
      assert.deepEqual(sheet.running.map(el => el.ordinal), shown.map(id => roles.indexOf(id)));
      assert.ok(sheet.running.every(el => el.content === null));
    }
  };
}
