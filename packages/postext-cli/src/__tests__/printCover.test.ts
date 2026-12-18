// `postext cover` (#1668): the print cover of a version from a book
// folder, as a PDF and as a picture of its front, and the EPUB's cover
// taken from it.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

/** A book folder with two print versions, a cover design and a cover
 *  Markdown; `production: false` leaves the versions out. */
function book(production = true): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-cover-'));
  mkdirSync(join(dir, 'chapters'));
  const text = Array.from({ length: 40 }, () => 'A line of the book, and another, to give the spine some pages.').join('\n\n');
  writeFileSync(join(dir, 'chapters', '01.md'), `---\ntitle: The Lantern\nauthor: Ann Reed\n---\n\n# One\n\n${text}\n`);
  writeFileSync(join(dir, 'cover.md'), ':::frame{slot="back"}\nA story of lighthouses.\n:::\n\n:::frame{slot="pastedown"}\nEx libris.\n:::\n');
  writeFileSync(join(dir, 'preset.json'), JSON.stringify({
    version: 2,
    id: 'lantern',
    name: 'The Lantern',
    locale: 'en',
    coverMarkdown: 'cover.md',
    chapters: [{ title: 'One', file: 'chapters/01.md' }],
    config: {
      page: { sizePreset: 'custom', width: { value: 150, unit: 'mm' }, height: { value: 230, unit: 'mm' } },
      ...(production ? {
        production: {
          versions: [
            { id: 'pb', name: 'Paperback', binding: 'perfect', isbn: '978-0-306-40615-7' },
            { id: 'hc', name: 'Hardcover', binding: 'case-flat' },
            { id: 'kdp', name: 'KDP', binding: 'kdp-paperback-white' },
          ],
        },
      } : {}),
      cover: { background: { hex: '#123456', model: 'hex' } },
    },
  }));
  return dir;
}

const pngSize = (bytes: Uint8Array) => {
  const v = new DataView(bytes.buffer, bytes.byteOffset);
  return { width: v.getUint32(16), height: v.getUint32(20) };
};

describe('postext cover', () => {
  it('writes the sheet of the first version as a one-page PDF, its spine measured from the book', () => {
    const dir = book();
    const r = run(['cover', '.', '-o', 'cover.pdf', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout);
    expect(report.cover.version).toBe('pb');
    expect(report.cover.spineMm).toBeGreaterThan(0);
    // Back, spine and front: wider than two trims.
    expect(report.cover.widthMm).toBeGreaterThan(300);
    expect(report.outputs[0]).toMatchObject({ kind: 'pdf', pages: 1 });
    expect(new TextDecoder().decode(readFileSync(join(dir, 'cover.pdf')).subarray(0, 5))).toBe('%PDF-');
  }, 60_000);

  it('paints the front cover as a picture the size of the trim', () => {
    const dir = book();
    const r = run(['cover', '.', '-o', 'front.png', '--dpi', '50'], dir);
    expect(r.code).toBe(0);
    const { width, height } = pngSize(new Uint8Array(readFileSync(join(dir, 'front.png'))));
    // 150 × 230 mm at 50 dpi.
    expect(width).toBe(Math.round((150 / 25.4) * 50));
    expect(height).toBe(Math.round((230 / 25.4) * 50));
  }, 60_000);

  it('paints a KDP proof: the whole sheet at KDP\'s size, guides and barcode box drawn', () => {
    const dir = book();
    const r = run(['cover', '.', '--print-version', 'kdp', '-o', 'proof.png', '--guides', '--dpi', '100', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout);
    const bytes = new Uint8Array(readFileSync(join(dir, 'proof.png')));
    const { width, height } = pngSize(bytes);
    expect(width).toBe(Math.round((report.cover.widthMm / 25.4) * 100));
    expect(height).toBe(Math.round(((230 + 2 * 3.175) / 25.4) * 100));
    // KDP: no spine text under 79 pages.
    expect(report.warnings.some((w: { kind: string }) => w.kind === 'cover.spineTextTooFewPages')).toBe(true);
  }, 60_000);

  it('draws the bleed edge on the proof only with --bleed-guide: the same sheet, a line along its edge', async () => {
    const { createCanvas, loadImage } = await import('@napi-rs/canvas');
    const dir = book();
    expect(run(['cover', '.', '--print-version', 'kdp', '-o', 'plain.png', '--guides', '--dpi', '100'], dir).code).toBe(0);
    expect(run(['cover', '.', '--print-version', 'kdp', '-o', 'bleed.png', '--bleed-guide', '--dpi', '100'], dir).code).toBe(0);
    const pixels = async (file: string) => {
      const image = await loadImage(readFileSync(join(dir, file)));
      const canvas = createCanvas(image.width, image.height);
      const g = canvas.getContext('2d');
      g.drawImage(image, 0, 0);
      return { width: image.width, height: image.height, data: g.getImageData(0, 0, image.width, image.height).data };
    };
    const plain = await pixels('plain.png');
    const bleed = await pixels('bleed.png');
    expect([bleed.width, bleed.height]).toEqual([plain.width, plain.height]);
    const at = (p: typeof plain, x: number, y: number) => Array.from(p.data.subarray((y * p.width + x) * 4, (y * p.width + x) * 4 + 3));
    // GUIDE_COLOR.bleed, #30a46c, on the sheet's four edges, and only
    // with the flag. The sheet is not a whole number of pixels, so the far
    // edges blend with what is under them.
    const off = (rgb: number[]) => Math.abs(rgb[0]! - 0x30) + Math.abs(rgb[1]! - 0xa4) + Math.abs(rgb[2]! - 0x6c);
    const mid = { x: Math.floor(plain.width / 2), y: Math.floor(plain.height / 2) };
    const edges: [number, number][] = [[0, mid.y], [plain.width - 1, mid.y], [mid.x, 0], [mid.x, plain.height - 1]];
    expect(at(bleed, 0, mid.y)).toEqual([0x30, 0xa4, 0x6c]);
    for (const [x, y] of edges) {
      expect(off(at(bleed, x, y))).toBeLessThan(80);
      expect(off(at(plain, x, y))).toBeGreaterThan(100);
    }
    // Away from the edge the two proofs are one picture.
    let differing = 0;
    for (let y = 2; y < plain.height - 2; y++) {
      for (let x = 2; x < plain.width - 2; x++) {
        const i = (y * plain.width + x) * 4;
        if (plain.data[i] !== bleed.data[i] || plain.data[i + 1] !== bleed.data[i + 1] || plain.data[i + 2] !== bleed.data[i + 2]) differing++;
      }
    }
    expect(differing).toBe(0);
  }, 60_000);

  it('takes another version and sheet, and keeps the other sheets\' frames out of the warnings', () => {
    const dir = book();
    const r = run(['cover', '.', '--print-version', 'hc', '--sheet', 'endpaper-front', '-o', 'ep.pdf', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout);
    expect(report.cover).toMatchObject({ version: 'hc', sheet: 'endpaper-front' });
    expect(report.pages).toBe(1);
    expect(report.warnings.map((w: { kind: string }) => w.kind)).not.toContain('cover.coverSlotUnknown');
  }, 60_000);

  it('fails with a message for a book with no print version or an unknown one', () => {
    expect(run(['cover', '.', '-o', 'c.pdf'], book(false)).stderr).toContain('no print version');
    const r = run(['cover', '.', '--print-version', 'nope', '-o', 'c.pdf'], book());
    expect(r.code).not.toBe(0);
    expect(r.stderr).toContain('no print version "nope" (it has pb, hc, kdp)');
  }, 60_000);

  it('gives the EPUB the front of the print cover', async () => {
    const dir = book();
    expect(run(['epub', '.', '-o', 'b.epub'], dir).code).toBe(0);
    const { unzipSync } = await import(Bun.resolveSync('fflate', resolve(import.meta.dir, '..', '..', '..', 'postext-epub'))) as { unzipSync: (b: Uint8Array) => Record<string, Uint8Array> };
    const files = unzipSync(new Uint8Array(readFileSync(join(dir, 'b.epub'))));
    const cover = Object.keys(files).find((p) => /images\/cover\.jpe?g$/.test(p));
    expect(cover).toBeDefined();
    // A JPEG, 1600 px on its long side.
    const jpeg = files[cover!]!;
    expect([jpeg[0], jpeg[1]]).toEqual([0xff, 0xd8]);
  }, 60_000);
});
