// Original in-memory section and running-element projection for #2571.
import { createHash } from 'node:crypto';
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = new URL('../../../', import.meta.url);
const require = createRequire(new URL('packages/postext-cli/package.json', root));
const library = (id) => import(pathToFileURL(require.resolve(id)).href);
const p = await library('postext'),
  fonts = await library('postext/shaping'),
  b = await library('postext/bundle');
assert.equal(p.activeEngineKind(), process.env.POSTEXT_ENGINE);
await fonts.measureWithFontFiles({});
const sources = [];
for (const [name, file, weights] of [
  ['Open Sans', 'OpenSans', [400, 600, 700]],
  ['EB Garamond', 'EBGaramond', [400, 700]],
  ['Nunito', 'nunito', [400, 700]],
  ['Fredoka', 'fredoka', [400, 500, 600, 700]],
]) {
  for (const w of weights)
    for (const italic of [false, true]) {
      if (italic && (name === 'Fredoka' || w === 600)) continue;
      const path =
        file[0] === file[0].toLowerCase()
          ? join(process.argv[2], file, w + '-' + (italic ? 'italic' : 'normal') + '.ttf')
          : new URL('packages/postext-cli/fonts/' + file + '-' + w + (italic ? 'i' : '') + '.ttf', root);
      const bytes = readFileSync(path),
        slant = italic ? 'italic' : 'normal';
      fonts.noteMeasuredFace(name, w, slant, bytes);
      assert.ok(p.registerFontCoverage(name, w, slant, bytes));
      sources.push({ name, w, slant, bytes });
    }
}

const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
const fontsUsed = sources.map(({ name, w, slant, bytes }) => [name, w, slant, hash(bytes)]);
const pt = (value) => ({ value, unit: 'pt' });
const reset = { elements: [] };
const label = (content, id = 'label', extra = {}) => ({
  kind: 'text',
  id,
  content,
  fontFamily: 'Open Sans',
  fontSize: pt(8),
  fontWeight: 400,
  italic: false,
  align: 'left',
  lineHeight: 1.5,
  overflow: 'wrap',
  placement: {
    anchor: { to: 'container', edge: 'top-left' },
    offset: { x: pt(2), y: pt(3) },
    size: { width: 'auto', height: 'auto' },
  },
  ...extra,
});
const slot = (content) => ({ elements: [label(content)] });
function sections() {
  return [
    { id: 'silent', hidden: true, numbered: false },
    {
      id: 'blue',
      hidden: true,
      numbered: false,
      header: slot('BLUE {chapterTitle}'),
      footer: slot('b{pageNumber}'),
    },
    { id: 'gold', hidden: true, numbered: false, header: slot('GOLD {chapterTitle}'), footer: reset },
    { id: 'mute', hidden: true, numbered: false, header: reset, footer: reset },
    { id: 'short', hidden: true, sectionEnd: 'heading', numbered: false, header: slot('SHORT') },
    { id: 'plate', numbered: false, header: slot('PLATE') },
    { id: 'display', numbered: false, fontWeight: 700 },
    {
      id: 'repeat',
      hidden: true,
      numbered: false,
      header: { elements: [label('Same', 'label', { fontSize: pt(14) })] },
    },
    { id: 'smaller', hidden: true, numbered: false, header: slot('Same') },
  ];
}
function config() {
  return {
    page: {
      dpi: 72,
      width: pt(340),
      height: pt(214),
      margins: { top: pt(28), bottom: pt(23), left: pt(20), right: pt(20) },
    },
    layout: { layoutType: 'single' },
    bodyText: {
      fontFamily: 'Open Sans',
      fontSize: pt(10),
      lineHeight: pt(13),
      textAlign: 'left',
      firstLineIndent: pt(0),
      snapToGrid: false,
      paragraphSpacing: pt(0),
    },
    header: slot('Normal {chapterTitle}'),
    footer: slot('p{pageNumber}'),
    headings: {
      fontFamily: 'Open Sans',
      balancing: { enabled: false },
      levels: [
        { level: 1, numbered: false, breakBefore: { enabled: true, parity: 'any' } },
        { level: 2, numbered: false, breakBefore: { enabled: false } },
      ],
    },
    headingStyles: sections(),
  };
}
const heading = (name, style = 'blue', extra = '') =>
  '# ' + name + ' {style="' + style + '" id="' + name.toLowerCase() + '"' + extra + '}';
const first = heading('Ocean'),
  second = heading('Shore', 'gold'),
  page = ':::pagebreak';
function* cases() {
  const path = 'apps/web/public/docs-examples/our-world-before.postext';
  const input = readFileSync(new URL(path, root));
  const { manifest, readFile } = b.openBundleZip(input);
  const title = 'Three pages';
  yield { name: 'our-world', path, hash: hash(input), manifest, readFile, measure: true };
  function* authored() {
    yield ['one', first];
    yield ['silent', heading('Dedication', 'silent') + '\n\nFor everyone.'];
    yield ['body', first + '\n\nBody.'];
    yield ['pair', first + '\n\n' + second];
    yield ['three', first + '\n\n' + second + '\n\n' + heading('Ridge', 'mute')];
    yield ['visible', heading('Shore', 'plate') + '\n\nBody.'];
    yield ['force-visible', heading('Shore', 'gold', ' hidden="false"') + '\n\nContent.'];
    yield ['force-hidden', heading('Shore', 'plate', ' hidden="true"') + '\n\nContent.'];
    yield ['force-level', '# Ordinary {hidden="true"}\n\nText.'];
    yield [
      'level',
      '# Ordinary\n\nText.',
      (c) => {
        c.headings.levels[0].hidden = true;
      },
    ];
    yield ['following', first + '\n\nBody.\n\n' + page + '\n\nMore.\n\n# Tail\n\nLast.'];
    yield ['subheading', first + '\n\n## Small {style="display"}\n\nInside.\n\n' + page + '\n\nStill here.'];
    yield ['short', heading('Brief', 'short') + '\n\nBody.\n\n' + page + '\n\n## Close\n\nMore.'];
    yield ['last-wins', first + '\n\n#' + second + '\n\nMore.'];
    yield [
      'sizes',
      heading('Big', 'repeat') + '\n\n' + heading('Small', 'smaller') + '\n\n' + heading('Large', 'repeat'),
    ];
    yield ['cleared', first + '\n\n' + heading('Mute', 'mute') + '\n\n# Plain\n\nBody.'];
    yield ['later', 'Page one.\n\n' + first + '\n\nPage two.'];
    yield ['manual', 'Page one.\n\n' + page + '\n\n' + first + '\n\nPage two.'];
    yield [
      'same',
      'First line.\n\n' + first + '\n\nSecond line.',
      (c) => {
        c.headingStyles[1].breakBefore = { enabled: false };
      },
    ];
    yield [
      'wide',
      'Start.\n\n' + first + '\n\nNarrow.',
      (c) => {
        c.headings.levels[0].span = 'page';
        c.layout = { layoutType: 'double' };
      },
    ];
    yield ['many', first + '\n\n' + Array(36).fill('Next line.').join('\n\n')];
    yield [
      'parity',
      'Title.\n\n' + first + '\n\nBody.',
      (c) => {
        c.headings.levels[0].breakBefore.parity = 'odd';
      },
    ];
    yield [
      'always',
      'Title.\n\n' + first + '\n\nBody.',
      (c) => {
        c.headings.levels[0].breakBefore.parity = 'always-odd';
      },
    ];
    yield [
      'manual-odd',
      'Title.\n\n' + page + '\n\n' + first + '\n\nBody.',
      (c) => {
        c.headings.levels[0].breakBefore.parity = 'odd';
      },
    ];
    yield [
      'blank-return',
      first + '\n\nBody.\n\n# Plain\n\nLast.',
      (c) => {
        c.headings.levels[0].breakBefore.parity = 'odd';
      },
    ];
    yield ['contents', ':::toc\n\n' + first + '\n\nBody.\n\n' + second + '\n\nLast.'];
    yield ['visible-start', '# Opening\n\nIntro.\n\n' + first + '\n\nLater.\n\n# Ordinary\n\nLast.'];
    yield ['end-part', first + '\n\nBody.\n\n:::part{title="Break"}\n\nText.\n\n:::'];
  }
  for (const [name, markdown, change] of authored()) {
    const raw = config();
    if (change) change(raw);
    const manifest = {
      version: 2,
      id: 'section',
      name: title,
      locale: 'en',
      configVersion: 29,
      config: raw,
      chapters: [{ file: 'one.md', title: 'Opening' }],
    };
    yield { name, markdown, manifest, readFile: async () => new TextEncoder().encode(markdown).buffer };
  }
}
function rect(b) {
  return [b.x, b.y, b.width, b.height];
}
function furniture(page, kind) {
  const blocks = page[kind]?.blocks ?? [];
  return blocks.map((b) => ({
    id: b.elementId ?? null,
    kind: b.kind,
    path: b.configPath ?? null,
    bounds: rect(b.bbox),
    lines: (b.lines ?? []).map((l) => [l.text, b.bbox.x + l.xOffset, l.baselineY, l.width]),
    image: b.fileId ?? null,
    clip: b.clip ?? false,
  }));
}
function project(doc) {
  return doc.pages.map((page, i) => {
    const blocks = doc.blocks.filter((b) => b.pageIndex === i && b.containerId === undefined);
    const headings = blocks
      .filter((b) => b.type === 'heading')
      .map((b) => ({
        level: b.headingLevel,
        hidden: !!b.hidden,
        id: b.attrs?.id ?? null,
        style: b.headingStyleId ?? null,
        text: b.lines.map((l) => l.text).join(' '),
        position: [b.bbox.x, b.bbox.y, b.bbox.height],
        source: [b.sourceStart, b.sourceEnd],
      }));
    return {
      label: page.pageLabel,
      blank: page.blankForForce ? 'force' : page.blankForParity ? 'parity' : null,
      headings,
      body: blocks
        .filter((b) => b.type === 'paragraph')
        .flatMap((b) => b.lines.map((l) => [l.text, l.bbox.x, l.bbox.y])),
      header: furniture(page, 'header'),
      footer: furniture(page, 'footer'),
    };
  });
}
for (const { manifest, readFile, ...c } of cases()) {
  const bundle = await b.readBundle(manifest, readFile);
  const fresh = () => b.buildBundle(bundle, { cache: p.createMeasurementCache() })[0];
  const doc = fresh(),
    pages = project(doc);
  const warnings = p.collectConfigWarnings(bundle.config).filter((x) => x.kind === 'contentInConfig');
  const ms = [];
  if (c.measure && process.argv.includes('--measure')) {
    for (let i = -5; i < 101; i++) {
      const before = performance.now(),
        next = fresh(),
        dt = performance.now() - before;
      if (i >= 0) ms.push(dt);
      assert.deepEqual(project(next), pages);
    }
  }
  console.log(JSON.stringify({ ...c, ...(c.path ? { fonts: fontsUsed } : { manifest }), pages, warnings, ms }));
}
