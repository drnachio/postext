import { beforeAll, describe, expect, it } from 'vitest';
import { buildBundle, initMathEngine, type VDTDocument } from 'postext';
import { loadPostextGuide } from '../presets/index.js';
import { guideFonts } from '../__tests__/fixtures/guideFonts.js';

guideFonts('ja');

// Advances of the characters the Japanese guide sets outside the CJK blocks,
// in thousandths of an em, read with fontkit from Noto Serif JP (instances
// 400 and 700 of the variable font Google Fonts serves) and Noto Sans JP
// (instance 500, for every weight of the sans): the book's faces, so the
// layout here breaks the lines where the Sandbox does (kerning aside). Every
// kanji, kana and full-width mark is one em in both faces; unlike the
// Chinese faces, the curly quotes and the bullet are proportional.
const LATIN = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~©·×–—‘’“”•…";
const ADVANCES = {
  serif: [256, 308, 376, 574, 550, 923, 779, 196, 364, 364, 478, 580, 327, 346, 327, 352, 557, 471, 558, 557, 555, 558, 558, 549, 558, 562, 327, 327, 580, 580, 580, 432, 912, 718, 670, 691, 770, 652, 629, 741, 853, 405, 403, 731, 625, 975, 796, 767, 641, 767, 715, 567, 659, 797, 714, 1053, 700, 687, 605, 344, 352, 344, 580, 563, 435, 557, 638, 538, 629, 547, 388, 566, 663, 332, 311, 607, 334, 974, 661, 596, 638, 607, 462, 473, 367, 653, 548, 838, 564, 552, 498, 374, 316, 374, 580, 821, 327, 1000, 563, 890, 232, 232, 426, 425, 336, 1000],
  serifBold: [250, 355, 447, 615, 589, 966, 803, 235, 400, 400, 485, 603, 335, 370, 335, 400, 593, 466, 594, 593, 593, 594, 594, 588, 594, 596, 335, 335, 603, 603, 603, 473, 970, 746, 708, 702, 789, 666, 648, 757, 864, 426, 428, 767, 642, 1001, 815, 785, 673, 785, 751, 597, 695, 818, 734, 1091, 726, 701, 627, 372, 400, 372, 603, 593, 447, 585, 672, 565, 658, 572, 402, 596, 687, 349, 335, 651, 355, 1008, 685, 623, 671, 640, 500, 499, 393, 678, 578, 874, 599, 582, 517, 380, 338, 380, 603, 837, 335, 1000, 593, 928, 245, 245, 464, 461, 358, 1000],
  sans: [225, 343, 518, 570, 570, 939, 706, 298, 356, 356, 484, 570, 298, 357, 298, 390, 570, 570, 570, 570, 570, 570, 570, 570, 570, 570, 298, 298, 570, 570, 570, 492, 972, 622, 667, 646, 699, 600, 566, 701, 741, 309, 549, 664, 558, 830, 734, 754, 648, 754, 656, 608, 611, 733, 594, 894, 596, 553, 607, 356, 390, 356, 570, 562, 615, 575, 629, 517, 630, 566, 346, 578, 621, 288, 289, 575, 298, 943, 624, 615, 630, 630, 409, 480, 396, 620, 545, 829, 526, 544, 491, 356, 281, 356, 570, 840, 574, 1000, 540, 900, 298, 298, 518, 518, 356, 1000],
};
const em = (font: string): number => parseFloat(font.split(/\s+/).find((t) => t.endsWith('px')) ?? '16');
function advance(text: string, font: string): number {
  const size = em(font);
  // Inline code is set in Geist Mono (#845): 600 thousandths for every
  // character it has (its CJK letters are set in the text's face).
  if (/Geist Mono/.test(font)) return size * Array.from(text).length * 0.6;
  const face = /Noto Serif JP/.test(font) ? (/\b(700|bold)\b/.test(font) ? ADVANCES.serifBold : ADVANCES.serif) : ADVANCES.sans;
  let w = 0;
  for (const ch of text) {
    const i = ch.codePointAt(0)! >= 0x2e80 ? -1 : LATIN.indexOf(ch);
    w += size * (i >= 0 ? face[i]! / 1000 : ch.codePointAt(0)! >= 0x2e80 ? 1 : 0.5);
  }
  return w;
}
class StubContext {
  font = '16px serif';
  letterSpacing = '0px';
  measureText(text: string) {
    const width = advance(text, this.font);
    return { width, actualBoundingBoxAscent: em(this.font) * 0.88, actualBoundingBoxDescent: em(this.font) * 0.12, fontBoundingBoxAscent: em(this.font) * 0.88, fontBoundingBoxDescent: em(this.font) * 0.12 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubContext {
    return new StubContext();
  }
};

// JIS X 4051's very strict level, the `ja` default (JLReq Appendix C.3):
// closing brackets, 、。，．, ・：；, ？！, iteration marks, ー, small kana and
// the wave dash never open a line; an opening bracket never ends one.
const PROHIBITED_START = /^[、。，．」』）〕】〉》・：；？！ゝゞヽヾ々ーぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ〜～]/;
const PROHIBITED_END = /[「『（〔【〈《]$/;
/** A last line of one kanji or kana, alone or with the marks after it:
 *  図, 版。, る」。 */
const SINGLE_CHARACTER = /^[぀-ヿ㐀-鿿][、。，．」』）〕】〉》！？]*$/u;

describe('the Japanese guide laid out as a book', () => {
  let docs: VDTDocument[] = [];
  beforeAll(async () => {
    await initMathEngine();
    const guide = await loadPostextGuide('ja');
    docs = buildBundle({
      chapters: guide.chapters.map((c) => ({ markdown: c.markdown })),
      config: guide.config,
      resources: guide.resources,
    });
  }, 120_000);

  it('sets every chapter vertically, each with pages', () => {
    expect(docs.length).toBe(21);
    for (const doc of docs) {
      expect(doc.pages.length).toBeGreaterThan(0);
      expect(doc.pages[0]!.flow?.writingMode).toBe('vertical-rl');
    }
  });

  it('reports no CJK line set short and no content warning in any chapter', () => {
    const warnings = docs.flatMap((doc, i) => (doc.contentWarnings ?? []).map((w) => ({ chapter: i + 1, ...w })));
    const nearMaths = (w: { text?: string }) => (w.text ?? '').includes('￼');
    expect(warnings.filter((w) => w.kind === 'cjkLooseLine' && !nearMaths(w))).toEqual([]);
    expect(warnings.filter((w) => w.kind !== 'cjkLooseLine').map((w) => w.kind)).toEqual([]);
  });

  it('sets no paragraph ending on a single character (泣き別れ)', () => {
    const runts: { chapter: number; text: string }[] = [];
    docs.forEach((doc, i) => {
      for (const block of doc.blocks) {
        if ((block.type !== 'paragraph' && block.type !== 'listItem') || block.lines.length < 2) continue;
        const last = block.lines[block.lines.length - 1]!.text.trim();
        if (SINGLE_CHARACTER.test(last)) runts.push({ chapter: i + 1, text: `${block.lines[block.lines.length - 2]!.text.slice(-12)}|${last}` });
      }
    });
    expect(runts).toEqual([]);
  });

  it('composes the body as Japanese, keeping the kinsoku of the very strict level', () => {
    let composed = 0;
    for (const doc of docs) {
      for (const block of doc.blocks) {
        if (block.type !== 'paragraph') continue;
        for (const line of block.lines) {
          if (line.cjkComposed) composed++;
          expect(line.hyphenated ?? false, line.text).toBe(false);
          expect(line.text.trim(), line.text).not.toMatch(PROHIBITED_START);
          expect(line.text.trim(), line.text).not.toMatch(PROHIBITED_END);
        }
      }
    }
    expect(composed).toBeGreaterThan(500);
  });

  it('numbers chapters 第一章 … 第十五章, parts 第一部 … 第五部 and figures by chapter', () => {
    const numbered = docs.flatMap((doc) => doc.blocks.filter((b) => b.type === 'heading' && b.headingLevel === 1 && b.numberPrefix)).map((b) => b.numberPrefix);
    expect(numbered).toEqual(['第一章', '第二章', '第三章', '第四章', '第五章', '第六章', '第七章', '第八章', '第九章', '第十章', '第十一章', '第十二章', '第十三章', '第十四章', '第十五章']);
    const book = JSON.stringify(docs.map((d) => d.pages));
    for (const part of ['第一部', '第二部', '第三部', '第四部', '第五部']) expect(book).toContain(part);
    expect(book).toContain('図1.1');
  });

  it('sets the section headings three lines deep and three characters down (行取り, 字下げ)', () => {
    const pitch = docs[3]!.blocks.find((b) => b.type === 'paragraph')!.lines[0]!.bbox.height;
    const body = (9.25 / 72) * 300;
    const headings = docs.flatMap((doc) => doc.blocks.filter((b) => b.type === 'heading' && b.headingLevel === 2 && !doc.pages[b.pageIndex]?.composed));
    expect(headings.length).toBeGreaterThan(30);
    for (const h of headings) {
      expect(h.bbox.height / pitch, h.lines[0]?.text).toBeCloseTo(3, 1);
      expect((h.lines[0]!.bbox.x - h.bbox.x) / body, h.lines[0]?.text).toBeCloseTo(3, 1);
    }
  });

  it('prints horizontal running heads and Arabic folios at the fore-edge side', () => {
    const body = docs[3]!.pages.filter((p) => p.role === 'body');
    expect(body.length).toBeGreaterThan(1);
    for (const page of body) {
      const head = page.header?.blocks?.flatMap((b) => ('lines' in b ? b.lines.map((l) => l.text) : []));
      const folio = page.footer?.blocks?.flatMap((b) => ('lines' in b ? b.lines.map((l) => l.text) : []));
      const even = (page.pageNumberValue ?? 0) % 2 === 0;
      if (even) expect(head, page.pageLabel).toEqual(['Postext入門']);
      else expect(head?.[0], page.pageLabel).toMatch(/^第一章/);
      expect(folio, page.pageLabel).toEqual([String(page.pageNumberValue)]);
    }
  });
});
