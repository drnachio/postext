// Write the current compatibility builder's covers for `compare.py`. Use every public book
// with every built-in binding, and the recorded covers of the recipes.
// `bun migration/covers/reference.ts OUT_FOLDER`.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { buildCover } from '../../../packages/postext/src/production/buildCover.ts';
import { BUILT_IN_BINDING_PROFILES } from '../../../packages/postext/src/defaults/output/production.ts';
import { readBundle } from '../../../packages/postext/src/bundle/index.ts';
import { extractFrontmatter } from '../../../packages/postext/src/parse/frontmatter.ts';

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..');
const out = process.argv[2]!;
mkdirSync(out, { recursive: true });
const jobs: any[] = [];
const results: any[] = [];

function picture(bytes: Uint8Array) {
  const kind = bytes[0] === 0x89 && bytes[1] === 0x50 ? 'png' : bytes[0] === 0xff && bytes[1] === 0xd8 ? 'jpeg' : undefined;
  return kind && `data:image/${kind};base64,${Buffer.from(bytes).toString('base64')}`;
}

// A picture of the book is the same in both, so its length is enough.
const short = (svg: string) => svg.replace(/base64,([^"]{200000,})/g, (_, data) => `base64,#${data.length}`);

function add(key: string, dir: string, locale: string | undefined, input: any) {
  jobs.push({ key, dir, locale, version: input.version, pages: input.pages, sheet: input.sheet ?? 'cover' });
  const built: any = buildCover(input);
  const plain = (issue: any) => ({ ...issue });
  if (!built.config) return results.push({ key, issues: built.issues.map(plain) });
  const { config, content, files, sheets, sheet, barcodeBox, issues } = built;
  results.push({
    key, sheet, barcodeBox, spine: sheets.spine, issues: issues.map(plain), page: config.page,
    template: config.pageTemplates.at(-1), styles: config.paragraphStyles, writing: config.layout?.writingMode,
    markdown: content.markdown,
    resources: content.resources.filter((r: any) => r.id.startsWith('postext-cover')).map(({ createdAt, updatedAt, ...r }: any) => r),
    files: Object.fromEntries(Object.entries(files).map(([id, bytes]) => [id, short(new TextDecoder().decode(bytes as Uint8Array))])),
  });
}

const presets = join(root, 'apps/web/public/presets');
for (const name of readdirSync(presets)) {
  const dir = join(presets, name);
  if (!existsSync(join(dir, 'preset.json'))) continue;
  const manifest = JSON.parse(readFileSync(join(dir, 'preset.json'), 'utf8'));
  const locales = [manifest.locale, ...(manifest.locales ?? Object.keys(manifest.localized ?? {}))].filter((l, i, all) => l && all.indexOf(l) === i).slice(0, 3);
  for (const locale of locales) {
    const book = await readBundle(manifest, async (path: string) => readFileSync(join(dir, path)).slice().buffer, { locale });
    const mirrorPictures: any = {};
    for (const r of book.resources as any[]) {
      const file = r.bitmap?.fileId;
      if (!file || !existsSync(join(dir, file))) continue;
      const href = picture(readFileSync(join(dir, file)));
      if (href) mirrorPictures[r.id] = { href, width: r.bitmap.width, height: r.bitmap.height };
    }
    const base = { config: book.config, markdown: book.coverMarkdown, metadata: extractFrontmatter(book.chapters[0].markdown).metadata, resources: book.resources, mirrorPictures };
    const own = book.config.production?.versions ?? [];
    for (const version of own) add(`${name}/${locale}/own/${version.id}`, dir, locale, { ...base, version, pages: 200 });
    for (const profile of BUILT_IN_BINDING_PROFILES as any[]) {
      const boards = profile.style.startsWith('case');
      for (const [i, pages] of [31, 340].entries()) {
        const version = { ...own[0], id: 'v', binding: profile.id, flaps: i === 1, spineOverride: undefined, overrides: undefined };
        for (const sheet of boards ? ['cover', 'jacket', 'endpaperFront', 'endpaperBack'] : ['cover'])
          add(`${name}/${locale}/${profile.id}/${pages}/${sheet}`, dir, locale, { ...base, version: JSON.parse(JSON.stringify(version)), pages, sheet });
      }
    }
  }
}
const recipes = JSON.parse(readFileSync(join(root, 'packages/postext/src/__tests__/production/coverRecipes.fixture.json'), 'utf8'));
for (const [i, { recipe, input }] of recipes.entries()) {
  const dir = join(out, `recipe-${i}`);
  mkdirSync(dir, { recursive: true });
  const { config, markdown, metadata, resources } = input;
  const locale = config.locale ?? 'en';
  const manifest = { version: 2, id: `recipe-${i}`, name: recipe, locale, configVersion: 29, config, resources, chapters: [{ title: 'A', file: 'a.md' }], coverMarkdown: 'cover.md' };
  writeFileSync(join(dir, 'preset.json'), JSON.stringify(manifest));
  writeFileSync(join(dir, 'cover.md'), markdown ?? '');
  writeFileSync(join(dir, 'a.md'), `---\n${Object.entries(metadata ?? {}).map(([key, value]) => `${key}: ${JSON.stringify(value)}`).join('\n')}\n---\n\nText.\n`);
  for (const sheet of ['cover', 'jacket', 'endpaperFront']) add(`recipe/${i}/${recipe}/${sheet}`, dir, locale, { ...input, version: typeof input.version === 'string' ? config.production.versions.find((v: any) => v.id === input.version) : input.version, sheet });
}

// Everything that a design can ask, also what it should not.
{
  const hex = (hex: string) => ({ hex, model: 'hex' });
  const chapter = (keywords: string, description: string) => ['---', 'title: "A * Title_"', 'subtitle: 12', 'author: "N. {N}"', `keywords: ${JSON.stringify(keywords)}`, `description: ${JSON.stringify(description)}`, '---', '', 'Text.', ''].join('\n');
  const bitmaps: any[] = [['wide', 40, 20], ['tall', 20, 50]];
  const zlib = await import('node:zlib');
  const png = (w: number, h: number) => {
    const chunk = (kind: string, data: Buffer) => {
      const body = Buffer.concat([Buffer.from(kind), data]);
      const size = Buffer.alloc(4), crc = Buffer.alloc(4);
      size.writeUInt32BE(data.length);
      crc.writeUInt32BE(zlib.crc32(body));
      return Buffer.concat([size, body, crc]);
    };
    const head = Buffer.from([0, 0, 0, w, 0, 0, 0, h, 8, 2, 0, 0, 0]);
    const rows = Buffer.concat(Array.from({ length: h }, (_, y) => Buffer.from([0, ...Array.from({ length: w }, (_, x) => [x * 6, y * 5, 90]).flat()])));
    return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
  };
  const path = [{ closed: true, nodes: [{ x: 0, y: 0.5, out: { x: 0, y: 0 } }, { x: 1, y: 0.5, in: { x: 1, y: 0 }, out: { x: 1, y: 1 } }, { x: 0.5, y: 1 }] }, { closed: false, nodes: [{ x: 0.1, y: 0.1 }, { x: 0.9, y: 0.9 }] }];
  const outline = [[{ x: 0, y: 0 }, { x: 1, y: 0.2 }, { x: 0.4, y: 1 }]];
  const shadow = { color: hex('#102030'), opacity: 0.6, x: 1.5, y: 2, blur: 3 };
  const at = (zone: string, x: number, y: number, width: number, height: number, more: any = {}) => ({ zone, x, y, width, height, basis: { width: 150, height: 220 }, ...more });
  const elements = [
    { id: 'plain', kind: 'box', color: hex('#AABBCC'), opacity: 0.4, ...at('front', 5, 5, 60, 30) },
    { id: 'round', kind: 'box', color: hex('#aabbcc80'), radius: 6, stroke: { color: hex('#112233'), width: 0.7 }, opacity: 0.8, ...at('back', 5, 5, 60, 30) },
    { id: 'fade', kind: 'box', color: hex('#ff0000'), gradient: { to: hex('#0000ff40'), angle: 35 }, radius: 4, ...at('front', 20, 60, 70, 20) },
    { id: 'sh"ade', kind: 'shape', color: hex('#00aa00'), path, shadow, stroke: { color: hex('#000000'), width: 0.4 }, ...at('front', 20, 90, 50, 40) },
    { id: 'line', kind: 'shape', path: [path[1]], stroke: { color: hex('bad"/>'), width: 0.5 }, ...at('flapFront', 10, 10, 30, 30) },
    { id: 'traced', kind: 'shape', outline, color: hex('#123456'), ...at('spine', 0, 40, 8, 8) },
    { id: 'across', kind: 'box', color: hex('#445566'), ...at('back', 100, 150, 9, 20, { to: { zone: 'front', x: 40, basis: 150 } }) },
    { id: 'own', kind: 'box', color: hex('#778899'), bleed: 'own', ...at('front', 100, 200, 60, 40) },
    { id: 'wide', kind: 'image', resourceId: 'wide', ...at('front', 90, 90, 40, 40) },
    { id: 'cut', kind: 'image', resourceId: 'tall', clip: outline, ...at('back', 90, 90, 40, 40) },
    { id: 'none', kind: 'image', ...at('back', 0, 0, 40, 40) },
    { id: 'list', kind: 'catalogue', columns: 2, gap: 4, first: 1, last: 3, stroke: { color: hex('#ff00ff'), width: 1 }, radius: 2, ...at('back', 20, 40, 60, 60) },
    { id: 'list2', kind: 'catalogue', ...at('flyleaf', 20, 40, 60, 60) },
    { kind: 'box', id: 'nan', color: hex('#010203'), zone: 'front', x: '1', y: null, width: 10, height: 10 },
  ];
  const cover = {
    background: hex('#fefefe'), zones: { spine: hex('#333333'), flapBack: hex('#33333380'), pastedown: hex('#eeeeee') },
    image: { resourceId: 'wide', area: 'front', focus: { x: 0.1, y: 0.9 } }, elements,
    effects: [{ id: 'glow', kind: 'image', resourceId: 'wide', clip: outline, ...at('front', 10, 150, 30, 30) }, { id: 'veil', kind: 'box', color: hex('#ffffff10'), shadow, ...at('spine', 1, 100, 6, 30) }],
    logos: [{ id: 'logo', kind: 'image', resourceId: 'tall', ...at('spine', 1, 200, 8, 15) }],
    finishes: [
      { id: 'a', process: 'varnish', shape: { element: 'wide' } }, { id: 'b', process: 'foil', sheen: 'matte', ink: { hex: '#C0C0C0', model: 'spot', spot: { name: 'Silver', cmyk: { c: 0, m: 0, y: 0, k: 30 } } }, shape: { element: 'cut' } },
      { id: 'c', process: 'emboss', shape: { element: 'round' } }, { id: 'd', process: 'deboss', shape: { box: at('front', 1, 1, 5, 5) } },
      { id: 'e', process: 'foil', shape: { outline, box: at('front', 60, 1, 5, 5) } }, { id: 'f', process: 'varnish', shape: { element: 'logo' } }, { id: 'g', process: 'varnish', shape: { element: 'nobody' } },
    ],
    textBoxes: [
      { name: 'one', rect: { x: 20, y: 20, width: 40, height: 20 }, anchor: { to: 'front', edge: 'bottom-right', x: -2, y: -3 }, next: 'two', maxHeight: 60, fit: { shrinkText: false, minScale: 0.7 } },
      { name: 'two', rect: { x: 20, y: 20, width: 30, height: 20 }, anchor: { to: 'one', edge: 'left-of', x: -2 }, next: 'one', verticalAlign: 'bottom' },
      { name: 'three', rect: { x: 30, y: 60, width: 30, height: 10 }, rotate: 90, anchor: { to: 'one', edge: 'above', y: -4 }, verticalAlign: 'middle' },
      { name: 'four', rect: { x: 30, y: 60, width: 30, height: 10 }, anchor: { to: 'three', edge: 'below' } }, { name: 'five', rect: { x: 1, y: 2, width: 3, height: 4 }, anchor: { to: 'six', edge: 'below' } },
      { name: 'six', rect: { x: 1, y: 2, width: 3, height: 4 }, anchor: { to: 'five', edge: 'below' } }, { name: 'front', rect: {} }, { name: 'a b' }, { name: 'one' },
      { name: 'seven', rect: { x: 5 }, anchor: { to: 'front', edge: 'below' }, next: 'nobody' }, { name: 'eight', rect: { width: 9, height: 9 }, anchor: { to: 'eight', edge: 'top' } },
    ],
    verticalAlign: { front: 'middle', back: 'bottom', spine: 'bottom' },
  };
  const catalogue = [{ id: 'x', title: 'One [a] $5', resource: 'wide' }, { id: 'y', title: 'Two', resource: 'tall' }, { id: 'z', title: 'Three' }];
  const markdown = [':::frame{slot="front"}', 'Any', ':::', '', ':::frame{slot="front" sheet="jacket, case"}', 'Own ñ', ':::', '', ':::frame{slot=back}', '::catalogue{numbers="upper-roman" last=2}', '', ' ::catalogue', '::catalogue{numbers=none first=3}', ':::', '', '::::frame{ slot=\'one\' }', 'x', '::::', '', ':::frame{slot=one}', 'again', ':::', ':::frame{slot=zzz sheet=box}', 'lost', ':::', ':::frame{slot=zzz}', 'lost', ':::'].join('\r\n');
  const listing = ['novel;novels;a title;free gift;' + 'ñ'.repeat(40) + ';b;c;d', '<b>x</b><font a="1">y</font><!-- z --> &amp; &#65; mail me.x@example.org. <'];
  const resources = bitmaps.map(([id, width, height]) => ({ id, typeId: 'figure', kind: 'bitmap', bitmap: { fileId: `${id}.png`, width, height }, ...(id === 'tall' ? { contour: { traced: { rows: 3, fileId: 'tall.png', threshold: 0.5, spans: [0.2, 0.6, -1, -1, 0.1, 0.9] } } } : {}) }));
  const variants: [string, any, any, any][] = [
    ['plain', cover, {}, {}], ['mirror', { ...cover, mirrorMargin: 2.5 }, {}, {}], ['narrow', { ...cover, mirrorMargin: 0.1, sheets: { jacket: { background: hex('#abcdef'), mirrorMargin: 1 }, endpapers: { elements, textBoxes: cover.textBoxes } } }, {}, {}],
    ['missing', { ...cover, mirrorMargin: 2, image: { resourceId: 'gone' } }, {}, {}],
    ['placed', { ...cover, barcode: { zone: 'flapBack', edge: 'top-left', x: 3, y: 4 }, barcodeMagnification: 0.5 }, {}, { isbnAddOn: '51299' }],
    ['outside', { ...cover, barcode: { zone: 'front', edge: 'right', x: 30 }, barcodeMagnification: 1.2 }, {}, { workIsbn: '978-0-306-40615-7', barcodeBy: 'book' }],
    ['rising', cover, { locale: 'ru' }, { isbn: 'bad', barcodeBy: 'printer' }], ['rtl', cover, { locale: 'ar', direction: 'rtl' }, { spineText: { minSpine: 1 } }],
    ['vertical', cover, { locale: 'ja', layout: { layoutType: 'single', writingMode: 'vertical-rl' } }, { barcodeBy: 'book', spineText: { minSpine: 2, direction: 'bottomToTop' } }],
  ];
  for (const [name, design, more, own] of variants) {
    const locale = more.locale ?? 'es';
    const folder = join(out, `design-${name}`);
    mkdirSync(folder, { recursive: true });
    const config = { locale, page: { sizePreset: 'custom', width: { value: 15, unit: 'cm' }, height: { value: 22, unit: 'cm' }, ...(more.direction || more.layout?.writingMode ? { binding: 'right' } : {}) }, bodyText: { fontSize: { value: 11, unit: 'pt' } }, ...more, cover: design, production: { collection: { catalogue, volume: 'y', isbn: '978-84-376-0494-7' } }, paragraphStyles: [{ id: 'cover-author', color: hex('#121212') }] };
    writeFileSync(join(folder, 'preset.json'), JSON.stringify({ version: 2, id: name, name, locale, configVersion: 29, config, resources, chapters: [{ title: 'A', file: 'a.md' }], coverMarkdown: 'cover.md' }));
    writeFileSync(join(folder, 'cover.md'), markdown);
    const text = chapter(listing[0]!, listing[1]!);
    writeFileSync(join(folder, 'a.md'), text);
    const mirrorPictures: any = {};
    for (const [id, width, height] of bitmaps) {
      const bytes = png(width, height);
      writeFileSync(join(folder, `${id}.png`), bytes);
      mirrorPictures[id] = { href: picture(bytes), width, height };
    }
    const input = { config: config as any, markdown, metadata: extractFrontmatter(text).metadata, resources: resources as any, mirrorPictures };
    for (const profile of BUILT_IN_BINDING_PROFILES as any[]) {
      const version = { id: 'v', binding: profile.id, flaps: true, isbn: '978-84-376-0494-7', ...own };
      for (const sheet of profile.style.startsWith('case') ? ['cover', 'jacket', 'endpaperFront', 'endpaperBack'] : ['cover'])
        add(`design-${name}/${profile.id}/${sheet}`, folder, locale, { ...input, version, pages: 400, sheet });
    }
  }
}
writeFileSync(join(out, 'jobs.json'), JSON.stringify(jobs));
writeFileSync(join(out, 'reference.json'), JSON.stringify(results));
console.log(jobs.length, 'covers');
