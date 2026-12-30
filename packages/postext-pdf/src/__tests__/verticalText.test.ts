import { layoutFaces } from './layoutFaces.js';
import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFRawStream, PDFRef, PDFStream, decodePDFRawStream } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { buildDocument, verticalFlowOf } from 'postext';
import type { PostextConfig } from 'postext';
import { renderToPdf } from '../pdf-backend/index.js';
import { parseFontString } from '../fontString.js';

// Issue #191: vertical text in the PDF. Upright characters are shown
// through an Identity-V twin of their font (the same CIDFont, the same
// ToUnicode), in their vertical forms where the font has one; Latin words
// and long numbers run sideways; a short number stands in one cell.

const FIXTURES = new URL('./fixtures/cjk/', import.meta.url);
const TC = new Uint8Array(fs.readFileSync(new URL('noto-serif-tc-vertical.ttf', FIXTURES)));
const SC = new Uint8Array(fs.readFileSync(new URL('noto-serif-sc-vertical.ttf', FIXTURES)));
layoutFaces({ 'Noto Serif TC': TC, 'Noto Serif SC': SC });
const faces = { tc: fontkit.create(Buffer.from(TC)), sc: fontkit.create(Buffer.from(SC)) };
const fontProvider = async (family: string) => (family.includes('SC') ? SC : TC);

/** Measures with the fixture fonts, as a browser would. */
class StubCtx {
  font = '';
  letterSpacing = '0px';
  measureText(s: string) {
    const f = parseFontString(this.font);
    const face = f?.family.includes('SC') ? faces.sc : faces.tc;
    const run = face.layout(s);
    const k = (f?.sizePx ?? 16) / face.unitsPerEm;
    let w = 0;
    for (const p of run.positions) w += p.xAdvance;
    const b = run.glyphs[0]?.bbox;
    return {
      width: w * k,
      actualBoundingBoxAscent: b ? b.maxY * k : 0,
      actualBoundingBoxDescent: b ? -b.minY * k : 0,
      actualBoundingBoxLeft: 0,
      actualBoundingBoxRight: w * k,
    };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (locale: 'zh-Hant' | 'zh-Hans', extra: PostextConfig = {}): PostextConfig => ({
  locale,
  page: { width: pt(300), height: pt(420), dpi: 72, margins: { top: pt(40), bottom: pt(40), left: pt(30), right: pt(30) } },
  layout: { writingMode: 'vertical-rl', layoutType: 'single' },
  bodyText: { fontFamily: locale === 'zh-Hant' ? 'Noto Serif TC' : 'Noto Serif SC', fontSize: pt(16), lineHeight: pt(24), firstLineIndent: pt(0), textAlign: 'left', hyphenation: { enabled: false } },
  headings: { fontFamily: locale === 'zh-Hant' ? 'Noto Serif TC' : 'Noto Serif SC' },
  header: { elements: [] },
  footer: { elements: [] },
  cjk: { punctuationWidth: 'fullwidth', compressAdjacent: false, trimLineStart: false, latinSpacing: { value: 0, unit: 'em' } },
  ...extra,
});

async function render(markdown: string, cfg: PostextConfig, accessible = false) {
  const doc = buildDocument({ markdown }, cfg);
  const bytes = await renderToPdf(doc, { fontProvider, accessible });
  const pdf = await PDFDocument.load(bytes);
  return { doc, pdf, bytes };
}

function pageOps(pdf: PDFDocument, index = 0): string {
  const contents = pdf.getPage(index).node.Contents();
  const refs = contents instanceof PDFArray ? contents.asArray() : [contents];
  return refs
    .map((ref) => {
      const s = pdf.context.lookup(ref);
      return s instanceof PDFRawStream ? new TextDecoder('latin1').decode(decodePDFRawStream(s).decode()) : '';
    })
    .join('\n');
}

/** The page's fonts by resource name: their dictionaries. */
function pageFonts(pdf: PDFDocument, index = 0): Map<string, PDFDict> {
  const fonts = pdf.getPage(index).node.Resources()!.lookup(PDFName.of('Font'), PDFDict);
  const out = new Map<string, PDFDict>();
  for (const [name, ref] of fonts.entries()) out.set(name.asString().replace(/^\//, ''), pdf.context.lookup(ref as PDFRef, PDFDict));
  return out;
}

/** The embedded font file of a Type0 font, opened with fontkit. */
function embeddedFace(pdf: PDFDocument, type0: PDFDict) {
  const cid = type0.lookup(PDFName.of('DescendantFonts'), PDFArray).lookup(0, PDFDict);
  const descriptor = cid.lookup(PDFName.of('FontDescriptor'), PDFDict);
  const file = descriptor.lookup(PDFName.of('FontFile2')) as PDFStream;
  const bytes = decodePDFRawStream(file as PDFRawStream).decode();
  return fontkit.create(Buffer.from(bytes));
}

/** Every upright run shown through a vertical twin: its font name, text
 *  matrix and the glyph ids it shows. */
function uprightShows(ops: string, fonts: Map<string, PDFDict>) {
  const out: Array<{ font: string; tm: number[]; cids: number[]; tj: number[] }> = [];
  let font = '';
  let tm: number[] = [];
  for (const line of ops.split('\n')) {
    const tf = /^\/(\S+) [\d.]+ Tf$/.exec(line);
    if (tf) font = tf[1]!;
    const m = /^([-\d. ]+) Tm$/.exec(line);
    if (m) tm = m[1]!.trim().split(/\s+/).map(Number);
    if (!/ (Tj|TJ)$/.test(line)) continue;
    if (fonts.get(font)?.get(PDFName.of('Encoding')) !== PDFName.of('Identity-V')) continue;
    const hex = [...line.matchAll(/<([0-9a-fA-F]+)>/g)].map((h) => h[1]!).join('');
    const cids: number[] = [];
    for (let i = 0; i < hex.length; i += 4) cids.push(parseInt(hex.slice(i, i + 4), 16));
    const tj = [...line.replace(/<[0-9a-fA-F]+>/g, ' ').replace(/ T[jJ]$/, '').matchAll(/-?\d+(?:\.\d+)?/g)].map((n) => Number(n[0]));
    out.push({ font, tm, cids, tj });
  }
  return out;
}

/** Where each upright run lands on the page: its text matrix taken through
 *  the `cm` operators in force, `[a b c d e f]` (y up). */
function placedUprightShows(ops: string, fonts: Map<string, PDFDict>): number[][] {
  type M = number[];
  const mul = (m: M, n: M): M => [
    m[0]! * n[0]! + m[1]! * n[2]!, m[0]! * n[1]! + m[1]! * n[3]!,
    m[2]! * n[0]! + m[3]! * n[2]!, m[2]! * n[1]! + m[3]! * n[3]!,
    m[4]! * n[0]! + m[5]! * n[2]! + n[4]!, m[4]! * n[1]! + m[5]! * n[3]! + n[5]!,
  ];
  let ctm: M = [1, 0, 0, 1, 0, 0];
  const stack: M[] = [];
  let font = '';
  let tm: M = [1, 0, 0, 1, 0, 0];
  const out: M[] = [];
  for (const line of ops.split('\n')) {
    if (line === 'q') stack.push(ctm);
    else if (line === 'Q') ctm = stack.pop() ?? ctm;
    const cm = /^([-\d. e]+) cm$/.exec(line);
    if (cm) ctm = mul(cm[1]!.trim().split(/\s+/).map(Number), ctm);
    const tf = /^\/(\S+) [\d.]+ Tf$/.exec(line);
    if (tf) font = tf[1]!;
    const m = /^([-\d. ]+) Tm$/.exec(line);
    if (m) tm = m[1]!.trim().split(/\s+/).map(Number);
    if (/ (Tj|TJ)$/.test(line) && fonts.get(font)?.get(PDFName.of('Encoding')) === PDFName.of('Identity-V')) out.push(mul(tm, ctm));
  }
  return out;
}

describe('vertical text in the PDF (#191)', () => {
  it('shows upright characters through an Identity-V twin sharing the font', async () => {
    const { pdf } = await render('此開卷第一回也。', config('zh-Hant'));
    const fonts = pageFonts(pdf);
    const twins = [...fonts.values()].filter((f) => f.get(PDFName.of('Encoding')) === PDFName.of('Identity-V'));
    expect(twins).toHaveLength(1);
    const horizontal = [...fonts.values()].find((f) => f.get(PDFName.of('Encoding')) === PDFName.of('Identity-H'));
    // The twin is written with its font: same CIDFont, same ToUnicode.
    const cidOf = (f: PDFDict) => f.lookup(PDFName.of('DescendantFonts'), PDFArray).get(0);
    if (horizontal) {
      expect(cidOf(twins[0]!)).toBe(cidOf(horizontal));
      expect(twins[0]!.get(PDFName.of('ToUnicode'))).toBe(horizontal.get(PDFName.of('ToUnicode')));
    }
    const cid = twins[0]!.lookup(PDFName.of('DescendantFonts'), PDFArray).lookup(0, PDFDict);
    expect(cid.lookup(PDFName.of('DW2'), PDFArray).asArray().map(String)).toEqual(['880', '-1000']);
    // One show for the whole line, its text matrix turned back upright.
    const shows = uprightShows(pageOps(pdf), fonts);
    expect(shows).toHaveLength(1);
    expect(shows[0]!.tm.slice(0, 4)).toEqual([0, 1, -1, 0]);
    expect(shows[0]!.cids).toHaveLength(8);
  });

  it('sets a mainland 。 in its vertical form and a Taiwan one as it is; 「 in its vertical form in both', async () => {
    for (const [locale, face] of [['zh-Hans', faces.sc], ['zh-Hant', faces.tc]] as const) {
      const { pdf } = await render('此「一」也。', config(locale));
      const fonts = pageFonts(pdf);
      const shows = uprightShows(pageOps(pdf), fonts);
      const cids = shows.flatMap((s) => s.cids);
      expect(cids).toHaveLength(6);
      const embedded = embeddedFace(pdf, fonts.get(shows[0]!.font)!);
      const bbox = (cid: number) => embedded.getGlyph(cid).bbox;
      // 「: the vertical form spans the cell across, its hook at the top.
      const bracket = bbox(cids[1]!);
      expect(bracket.maxX - bracket.minX).toBeGreaterThan(600);
      const vBracket = face.layout('「', ['vert']).glyphs[0]!.bbox;
      expect(bracket.minY).toBe(vBracket.minY);
      const stop = bbox(cids[5]!);
      if (locale === 'zh-Hans') {
        // The top right quadrant of the cell.
        expect(stop.minX).toBeGreaterThan(500);
        expect(stop.minY).toBeGreaterThan(400);
      } else {
        // Centred.
        expect((stop.minX + stop.maxX) / 2).toBeCloseTo(500, -2);
        expect((stop.minY + stop.maxY) / 2).toBeCloseTo(380, -2);
      }
    }
  });

  it('sets a single dash in its vertical form (vert with fwid), a 破折号 as one rule turned down the column', async () => {
    const isRule = (face: ReturnType<typeof embeddedFace>) => (cid: number) => {
      const b = face.getGlyph(cid).bbox;
      return b.maxY - b.minY > 700 && b.maxX - b.minX < 100;
    };
    // A single dash: one show of the vertical form, a rule down the middle
    // of its cell.
    const single = await render('此—也', config('zh-Hant'));
    const singleFonts = pageFonts(single.pdf);
    const singleShows = uprightShows(pageOps(single.pdf), singleFonts);
    const embedded = embeddedFace(single.pdf, singleFonts.get(singleShows[0]!.font)!);
    const dashes = singleShows.filter((s) => s.cids.length === 1 && isRule(embedded)(s.cids[0]!));
    expect(dashes).toHaveLength(1);
    const bbox = embedded.getGlyph(dashes[0]!.cids[0]!).bbox;
    expect((bbox.minX + bbox.maxX) / 2).toBeCloseTo(500, -1);
    // A 破折号: its vertical forms would leave blank at both ends of each
    // cell (0.07 em), so each dash is shown turned with the frame, the
    // horizontal glyph under an unturned text matrix, stretched down the
    // column (Tz) into one rule.
    const { doc, pdf } = await render('此——也', config('zh-Hant'));
    const ops = pageOps(pdf);
    const fonts = pageFonts(pdf);
    const shows = uprightShows(ops, fonts);
    expect(shows.some((s) => s.cids.some(isRule(embeddedFace(pdf, fonts.get(s.font)!))))).toBe(false);
    const stretched = [...ops.matchAll(/([\d.]+) Tz\s+q[\s\S]*?\/(\S+) [\d.]+ Tf[\s\S]*?(-?[\d.]+) (-?[\d.]+) (-?[\d.]+) (-?[\d.]+) (-?[\d.]+) (-?[\d.]+) Tm[\s\S]*?ET\s+Q\s+100 Tz/g)];
    expect(stretched).toHaveLength(2);
    const segs = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!.segments!.filter((s) => s.text === '—');
    for (const [i, m] of stretched.entries()) {
      expect(Number(m[1])).toBeCloseTo(segs[i]!.inkScale! * 100, 2);
      expect(Number(m[1])).toBeGreaterThan(100);
      expect(fonts.get(m[2]!)?.get(PDFName.of('Encoding'))).toBe(PDFName.of('Identity-H'));
      expect([m[3], m[4], m[5], m[6]].map(Number)).toEqual([1, 0, 0, 1]);
    }
    expect(Number(stretched[1]![7]) - Number(stretched[0]![7])).toBeCloseTo(16 + segs[1]!.inkOffset! - segs[0]!.inkOffset!, 3);
  });

  it('places the pen so every em box is centred on the column axis, one em apart', async () => {
    const { doc, pdf } = await render('此開卷也', config('zh-Hant'));
    const page = doc.pages[0]!;
    const line = page.columns[0]!.blocks[0]!.lines[0]!;
    const show = uprightShows(pageOps(pdf), pageFonts(pdf))[0]!;
    const axisFlowY = line.baseline - (verticalFlowOf(page)!.centralBaselines?.['Noto Serif TC'] ?? 0.38) * 16;
    // Flow points: x along the line, y from the frame's top (y up).
    expect(show.tm[5]).toBeCloseTo(420 - axisFlowY, 3);
    // The pen at the vertical origin (0.88 em above the baseline): the cell
    // top when the em box's centre is 0.38 em above it.
    const central = verticalFlowOf(page)!.centralBaselines?.['Noto Serif TC'] ?? 0.38;
    expect(show.tm[4]).toBeCloseTo(line.bbox.x + 16 * (0.5 - (0.88 - central)), 3);
  });

  it('stands each column in the middle of its line box, and a design title in the middle of its own line (#188)', async () => {
    const { doc, pdf } = await render('此開卷也', config('zh-Hant'));
    const line = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!;
    const show = uprightShows(pageOps(pdf), pageFonts(pdf))[0]!;
    expect(show.tm[5]).toBeCloseTo(420 - (line.bbox.y + line.bbox.height / 2), 3);
    // An opener title of 40 pt on a line of 40 pt: the same, in its own box.
    const opened = await render('# 桃園結義\n\n此開卷也', config('zh-Hant', {
      headings: { fontFamily: 'Noto Serif TC', levels: [{ level: 1, breakBefore: { enabled: false }, advancedDesign: { enabled: true, minHeight: pt(95), slot: { elements: [
        { kind: 'text', id: 't', content: '{titleText}', fontFamily: 'Noto Serif TC', fontSize: pt(40), lineHeight: 1, overflow: 'clip', placement: { anchor: { to: 'container', edge: 'top-left' }, offset: { x: pt(20), y: pt(19) } } },
      ] } } }] },
    }));
    const page = opened.doc.pages[0]!;
    const slot = page.openerBand ?? page.columns[0]!.blocks.find((b) => b.designOverlay)!.designOverlay!;
    const title = slot.blocks.find((b) => b.kind === 'text')!;
    const sized: number[] = [];
    let size = 0;
    for (const op of pageOps(opened.pdf).split('\n')) {
      const tf = /^\/\S+ ([\d.]+) Tf$/.exec(op);
      if (tf) size = Number(tf[1]);
      const tm = /^([-\d. ]+) Tm$/.exec(op);
      if (tm && size === 40) sized.push(Number(tm[1]!.trim().split(/\s+/)[5]));
    }
    expect(sized.length).toBeGreaterThan(0);
    for (const y of sized) expect(y).toBeCloseTo(420 - (title.bbox.y + title.bbox.height / 2), 3);
  });

  it('sets a cluster of several glyphs in one cell, the characters after it where they were measured (#191 review)', async () => {
    // 此 with a combining acute the font does not compose: two glyphs (the
    // fixture has no acute: .notdef). In one show the second would push
    // every glyph after it down one em.
    const { doc, pdf } = await render('此\u0301開卷也', config('zh-Hant'));
    const page = doc.pages[0]!;
    const line = page.columns[0]!.blocks[0]!.lines[0]!;
    expect(line.bbox.width).toBeCloseTo(4 * 16, 3);
    const ops = pageOps(pdf);
    const shows = uprightShows(ops, pageFonts(pdf));
    // The twin shows only the three characters after the cluster, from the
    // second cell on.
    expect(shows.flatMap((s) => s.cids)).toHaveLength(3);
    const central = verticalFlowOf(page)!.centralBaselines?.['Noto Serif TC'] ?? 0.38;
    expect(shows[0]!.tm[4]).toBeCloseTo(line.bbox.x + 16 + 16 * (0.5 - (0.88 - central)), 3);
    // The cluster: shaped horizontally, stood upright in the first cell.
    const cluster = [...ops.matchAll(/0 1 -1 0 ([-\d.]+) [-\d.]+ Tm/g)].map((m) => Number(m[1]));
    expect(cluster.some((x) => Math.abs(x - (line.bbox.x + 8 + central * 16)) < 0.01)).toBe(true);
  });

  it('sets each letter of an :upright run in its own cell, never a ligature of two', async () => {
    // Fraunces ligates f+f+i, f+i and f+f by default: shaped together, the
    // six letters of "office" would be four glyphs of one em each, and the
    // two cells after them empty.
    const fraunces = new Uint8Array(fs.readFileSync(new URL('../../../../apps/web/public/fonts/Fraunces-Regular.ttf', import.meta.url)));
    expect(fontkit.create(Buffer.from(fraunces)).layout('office').glyphs).toHaveLength(4);
    const doc = buildDocument({ markdown: ':upright[office]' }, config('zh-Hant'));
    const line = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!;
    expect(line.bbox.width).toBeCloseTo(6 * 16, 3);
    const pdf = await PDFDocument.load(await renderToPdf(doc, { fontProvider: async () => fraunces, accessible: false }));
    const cids = uprightShows(pageOps(pdf), pageFonts(pdf)).flatMap((s) => s.cids);
    // o f f i c e: one glyph per cell, the two f's the same glyph.
    expect(cids).toHaveLength(6);
    expect(cids[1]).toBe(cids[2]);
    expect(new Set(cids).size).toBe(5);
  });

  it('spreads a justified vertical line with TJ numbers that move the pen down', async () => {
    const cfg = config('zh-Hant');
    cfg.bodyText = { ...cfg.bodyText, textAlign: 'justify' };
    // A full line is one em short of the measure: the gaps take it.
    const text = '此開卷第一回也作者自云因曾歷過一番夢幻之後故將真事隱去而借通靈之說撰石頭記書';
    const { pdf } = await render(text, cfg);
    const shows = uprightShows(pageOps(pdf), pageFonts(pdf));
    const spread = shows.find((s) => s.tj.length > 0);
    expect(spread).toBeDefined();
    expect(spread!.tj.every((n) => n > 0)).toBe(true);
  });

  it('sets Latin words and long numbers sideways and short numbers upright in one cell', async () => {
    const { pdf } = await render('今天是2026年9月28日，用iPhone拍照，:tcy[12345]。', config('zh-Hant'));
    const ops = pageOps(pdf);
    // Sideways: an unturned text matrix inside the page's frame.
    expect(ops).toMatch(/1 0 0 1 [-\d.]+ [-\d.]+ Tm/);
    // Upright cells of a horizontal font: 28 at full width, 12345 squeezed.
    const cells = [...ops.matchAll(/0 ([\d.]+) -1 0 [-\d.]+ [-\d.]+ Tm\s+(<[0-9a-fA-F]+> Tj|\[[^\]]*\] TJ)/g)].map((m) => Number(m[1]));
    expect(cells).toContain(1);
    expect(cells.some((k) => k < 1)).toBe(true);
  });

  // #222: a number between two Latin words runs sideways with them; one
  // next to a Chinese character stands in its cell.
  it('sets a short number inside a Latin sentence sideways with it', async () => {
    /** The numbers set in one upright cell: shows of a horizontal font
     *  under a turned text matrix. */
    const cellsOf = (pdf: PDFDocument) => {
      const fonts = pageFonts(pdf);
      let font = '';
      let turned = false;
      let n = 0;
      for (const line of pageOps(pdf).split('\n')) {
        const tf = /^\/(\S+) [\d.]+ Tf$/.exec(line);
        if (tf) font = tf[1]!;
        const tm = /^([-\d. ]+) Tm$/.exec(line);
        if (tm) turned = /^0 [\d.]+ -1 0 /.test(tm[1]!.trim());
        if (/ (Tj|TJ)$/.test(line) && turned && fonts.get(font)?.get(PDFName.of('Encoding')) !== PDFName.of('Identity-V')) n++;
      }
      return n;
    };
    const { pdf } = await render('書中寫道 printed in 49 and 32 copies 等語，第28回。', config('zh-Hant'));
    // One upright cell: 28. 49 and 32 are shown sideways with the words.
    expect(cellsOf(pdf)).toBe(1);
    const chinese = await render('書中寫道第49回與第32回等語，第28回。', config('zh-Hant'));
    expect(cellsOf(chinese.pdf)).toBe(3);
  });

  it('reads every vertical line as written (/ActualText)', async () => {
    const { pdf } = await render('今天是2026年9月28日，用iPhone拍照。', config('zh-Hant'));
    const ops = pageOps(pdf);
    const texts = [...ops.matchAll(/\/ActualText <([0-9A-Fa-f]+)>/g)].map((m) => PDFHexString.of(m[1]!).decodeText());
    expect(texts.join('')).toContain('今天是2026年9月28日，用iPhone拍照。');
  });

  it('declares the vertical writing mode on the Document element and passes the page’s headings to the outline at the column top', async () => {
    const { doc, pdf } = await render('# 第一回\n\n此開卷第一回也。', config('zh-Hant'), true);
    const root = pdf.catalog.lookup(PDFName.of('StructTreeRoot'), PDFDict);
    const docElem = root.lookup(PDFName.of('K'), PDFArray).lookup(0, PDFDict);
    const attrs = docElem.lookup(PDFName.of('A'), PDFDict);
    expect(attrs.get(PDFName.of('O'))).toBe(PDFName.of('Layout'));
    expect(attrs.get(PDFName.of('WritingMode'))).toBe(PDFName.of('TbRl'));
    const outlines = pdf.catalog.lookup(PDFName.of('Outlines'), PDFDict);
    const first = outlines.lookup(PDFName.of('First'), PDFDict);
    const dest = first.lookup(PDFName.of('Dest'), PDFArray).asArray();
    const heading = doc.pages[0]!.columns[0]!.blocks.find((b) => b.type === 'heading')!;
    expect(Number(String(dest[3]))).toBeCloseTo(420 - heading.bbox.x, 3);
  });

  it('sets a vertical running head down the fore-edge in its own turned frame (#192)', async () => {
    const cfg = config('zh-Hant', {
      page: { width: pt(300), height: pt(420), dpi: 72, margins: { top: pt(40), bottom: pt(40), left: pt(30), right: pt(50), mirror: true } },
      header: { elements: [{ kind: 'text', id: 'h', content: '第一回', writingMode: 'vertical-rl', fontFamily: 'Noto Serif TC', fontSize: pt(8), overflow: 'clip', placement: { anchor: { to: 'outer', edge: 'top' }, offset: { y: { value: 4, unit: 'em' } } } }] },
    });
    const { doc, pdf } = await render('此開卷第一回也。', cfg);
    const head = doc.pages[0]!.header!.blocks.find((b) => b.kind === 'text')!;
    const { x, y, width } = head.bbox;
    const ops = pageOps(pdf);
    // The block's frame: a quarter turn clockwise about its box's top right.
    const frame = `0 -1 1 0 ${+(x + width - 420).toFixed(4)} ${+(420 - y).toFixed(4)} cm`;
    expect(ops.replace(/(\d+\.\d{4})\d+/g, '$1')).toContain(frame.replace(/(\d+\.\d{4})\d+/g, '$1'));
    const after = ops.slice(ops.indexOf(' cm', ops.lastIndexOf('0 -1 1 0 ')));
    const shows = uprightShows(after, pageFonts(pdf));
    expect(shows.flatMap((sh) => sh.cids)).toHaveLength(3);
  });

  it('sets the orientation marks of a vertical running head (#190, #192 review)', async () => {
    const cfg = config('zh-Hant', {
      page: { width: pt(300), height: pt(420), dpi: 72, margins: { top: pt(40), bottom: pt(40), left: pt(30), right: pt(50), mirror: true } },
      header: { elements: [{ kind: 'text', id: 'h', content: '第:tcy[12345]回:upright[GDP]', inlineMarks: true, writingMode: 'vertical-rl', fontFamily: 'Noto Serif TC', fontSize: pt(8), overflow: 'clip', placement: { anchor: { to: 'outer', edge: 'top' } } }] },
    });
    const { doc, pdf } = await render('此開卷第一回也。', cfg);
    const head = doc.pages[0]!.header!.blocks.find((b) => b.kind === 'text')!;
    expect(head.kind === 'text' && head.lines[0]!.runs?.some((r) => r.tcy)).toBe(true);
    const ops = pageOps(pdf);
    const after = ops.slice(ops.indexOf(' cm', ops.lastIndexOf('0 -1 1 0 ')));
    // 12345 upright in one cell, squeezed across by its text matrix.
    const cells = [...after.matchAll(/0 ([\d.]+) -1 0 [-\d.]+ [-\d.]+ Tm/g)].map((m) => Number(m[1]));
    expect(cells.some((k) => k < 1)).toBe(true);
    // 第, 回 and G, D, P upright through the twin, one glyph a cell.
    expect(uprightShows(after, pageFonts(pdf)).flatMap((sh) => sh.cids)).toHaveLength(5);
  });

  it('sets readings, note rows and marks down the column (#193–#195)', async () => {
    const cfg = config('zh-Hant', { bodyText: { fontFamily: 'Noto Serif TC', fontSize: pt(16), lineHeight: pt(32), firstLineIndent: pt(0), textAlign: 'left', hyphenation: { enabled: false } } });
    const { doc, pdf } = await render('此:dots[真事]隱:ruby[開卷]{rt="GD PA"}:ruby[回]{rt="ㄏㄨㄟˊ"}:warichu[甲乙丙丁]也', cfg);
    const line = doc.pages[0]!.columns[0]!.blocks[0]!.lines[0]!;
    const ops = pageOps(pdf);
    const fonts = pageFonts(pdf);
    // Everything after the flow's frame is entered.
    const flow = ops.slice(ops.indexOf(' cm', ops.indexOf('0 -1 1 0 ')));
    const shows = uprightShows(flow, fonts);
    const sizeOf = (font: string) => Number(new RegExp(`/${font} ([\\d.]+) Tf`).exec(flow)![1]);
    // The note: two rows through the twin at half the size, the upper one
    // (read first) nearer the flow's top, the right of the column.
    const rows = shows.filter((sh) => /V-/.test(sh.font) && sh.cids.length === 2 && flow.includes(`/${sh.font} 8 Tf`)).filter((sh) => sh.tm[4]! > line.bbox.x + 16 * 6);
    expect(rows).toHaveLength(2);
    expect(rows[0]!.tm[5]!).toBeGreaterThan(rows[1]!.tm[5]!);
    // Pinyin runs sideways with the horizontal font at the ruby size.
    expect(flow).toMatch(/Tf\n[^\n]*\n?1 0 0 1 [\d.]+ [\d.]+ Tm\n\[? ?<[0-9A-F]{4}>/);
    expect(sizeOf(shows[0]!.font)).toBe(16);
    // Zhuyin at 0.3 em through the twin: the symbols' column, then the
    // tone mark standing upright in a show of its own (UAX #50 would turn
    // it sideways).
    const zhuyin = [...flow.matchAll(/V-\d+ 4\.8 Tf\n[^\n]*\n?0 1 -1 0 [\d.]+ [\d.]+ Tm\n<([0-9a-fA-F]+)> Tj/g)].map((m) => m[1]!.length / 4);
    expect(zhuyin).toEqual([3, 1]);
    // The dots: two filled circles drawn in the flow's frame after the
    // line's text.
    const after = flow.slice(flow.lastIndexOf(' Tj'));
    expect(after.match(/ c\n/g)!.length).toBe(8);
    expect(after.match(/\nf\n/g)!.length).toBe(2);
  });

  it('leaves horizontal Chinese text without a twin', async () => {
    const { pdf } = await render('此開卷第一回也。', config('zh-Hant', { layout: { writingMode: 'horizontal-tb', layoutType: 'single' } }));
    const fonts = pageFonts(pdf);
    expect([...fonts.values()].some((f) => f.get(PDFName.of('Encoding')) === PDFName.of('Identity-V'))).toBe(false);
  });
});

describe('a composed page’s frame set in its own writing mode (#944)', () => {
  const horizontal = (mode?: 'vertical-rl'): PostextConfig => {
    const base = config('zh-Hant');
    return {
      ...base,
      layout: { layoutType: 'single' },
      pageTemplates: [{
        id: 'sheet',
        frames: [
          { name: 'main', flow: true, width: pt(120), height: pt(200), placement: { anchor: { to: 'container', edge: 'top-left' } } },
          { name: 'side', width: pt(60), height: pt(200), placement: { anchor: { to: 'container', edge: 'top-right' } }, ...(mode ? { writingMode: mode } : {}) },
        ],
      }],
    } as PostextConfig;
  };
  const md = '::::page{template="sheet"}\nThe page.\n\n:::frame{slot="side"}\n此開卷第一回也\n:::\n::::\n';

  it('a vertical frame on a horizontal page shows its characters upright through the Identity-V twin', async () => {
    const { pdf } = await render(md, horizontal('vertical-rl'));
    const fonts = pageFonts(pdf);
    const shows = uprightShows(pageOps(pdf), fonts);
    expect(shows.length).toBeGreaterThan(0);
    expect(shows.reduce((n, s) => n + s.cids.length, 0)).toBe(7);
  });

  it('the same frame in the page’s own mode is set across, as before', async () => {
    const { pdf } = await render(md, horizontal());
    expect(uprightShows(pageOps(pdf), pageFonts(pdf))).toHaveLength(0);
  });

  it('a vertical frame on a right-to-left page shows its characters upright too, in the box the mirrored flow puts it in (#960)', async () => {
    const { pdf } = await render(md, { ...horizontal('vertical-rl'), direction: 'rtl' });
    const shows = uprightShows(pageOps(pdf), pageFonts(pdf));
    expect(shows.reduce((n, s) => n + s.cids.length, 0)).toBe(7);
    // The same frame on a left-to-right page, 180 pt to the right (the
    // flow's top right is the sheet's left on this page): glyphs turned
    // as there, not over by the page's counter-flip.
    const placed = (r: Awaited<ReturnType<typeof render>>) => placedUprightShows(pageOps(r.pdf), pageFonts(r.pdf));
    const rtl = placed({ pdf } as never);
    const ltr = placed(await render(md, horizontal('vertical-rl')));
    expect(rtl.length).toBe(ltr.length);
    expect(rtl.length).toBeGreaterThan(0);
    rtl.forEach((m, i) => {
      for (let k = 0; k < 4; k++) expect(m[k]!).toBeCloseTo(ltr[i]![k]!, 3);
      expect(m[4]! - (ltr[i]![4]! - 180)).toBeCloseTo(0, 1);
      expect(m[5]!).toBeCloseTo(ltr[i]![5]!, 1);
    });
  });
});
