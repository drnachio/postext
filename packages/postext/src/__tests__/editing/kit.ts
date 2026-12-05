// What the tests of the editing layout (#1788) share: pages in the four
// settings the issue names, and the caret of an offset as a stop on a line.
import { expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretRect, type CaretLine } from '../../geometry/rangeGeometry.js';
import type { VDTDocument } from '../../vdt.js';
import type { PostextConfig, Resource } from '../../types.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const page = { width: pt(300), height: pt(420), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } };

/** A page set one way, the text it is set with and the side its lines
 *  run to on the sheet. */
export interface Setting {
  name: string;
  config: PostextConfig;
  /** A paragraph of several lines, and two words. */
  long: string;
  a: string;
  b: string;
  /** +1: the caret moves towards greater coordinates along a line. */
  sign: 1 | -1;
}

const LATIN = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen before the flow.';
const ARABIC = 'مشى النحال بين الخلايا عند الفجر ورفع كل غطاء بعناية وقرأ الإطارات بحثا عن الحضنة والعسل والملكة قبل موسم الرحيق';
const CHINESE = '此開卷第一回也 作者自云 因曾歷過一番夢幻之後 故將真事隱去 而借通靈之說 撰此石頭記一書也 故曰甄士隱云云';

const base = (extra: Partial<PostextConfig>): PostextConfig => ({
  locale: 'en',
  page,
  bodyText: { fontSize: pt(10), lineHeight: pt(14), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
  layout: { columns: 1 },
  ...extra,
} as PostextConfig);

export const JUSTIFIED: Setting = { name: 'justified', config: base({}), long: LATIN, a: 'One', b: 'Two', sign: 1 };
export const CENTRED: Setting = { name: 'centred', config: base({ bodyText: { fontSize: pt(10), lineHeight: pt(14), textAlign: 'center' } } as Partial<PostextConfig>), long: LATIN, a: 'One', b: 'Two', sign: 1 };
export const RIGHT_TO_LEFT: Setting = { name: 'right-to-left', config: base({ locale: 'ar', direction: 'rtl' }), long: ARABIC, a: 'سلام', b: 'عسل', sign: -1 };
export const VERTICAL: Setting = { name: 'vertical', config: base({ locale: 'zh-Hant', layout: { columns: 1, writingMode: 'vertical-rl' }, bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' } } as Partial<PostextConfig>), long: CHINESE, a: '甄士隱', b: '賈雨村', sign: 1 };
export const SETTINGS = [JUSTIFIED, CENTRED, RIGHT_TO_LEFT, VERTICAL];

export function build(markdown: string, config: PostextConfig, editing = true, resources?: Resource[]): VDTDocument {
  return buildDocument({ markdown, ...(resources ? { resources } : {}), ...(editing ? { editing: true } : {}) }, config, createMeasurementCache());
}

/** A caret as a stop: the line it is on (`line`, a key), how far along it
 *  (`at`) and the point at its middle, on the sheet. */
export interface Stop {
  line: string;
  at: number;
  x: number;
  y: number;
  caret: CaretLine;
}

/** The caret of `offset`, which must be on the pages. */
export function stopAt(doc: VDTDocument, offset: number): Stop {
  const caret = caretRect(doc, offset);
  expect(caret, `caret at ${offset}`).not.toBeNull();
  const c = caret!;
  // Across a horizontal line the caret runs down the sheet; across a
  // vertical one, along x.
  const upright = Math.abs(c.to.y - c.from.y) >= Math.abs(c.to.x - c.from.x);
  const line = `${c.pageIndex}:${c.blockId}:${Math.round((upright ? c.from.y : c.from.x) * 10)}`;
  return { line, at: upright ? c.from.x : c.from.y, x: (c.from.x + c.to.x) / 2, y: (c.from.y + c.to.y) / 2, caret: c };
}

/** Every offset of `[from, to]` has a caret, and on each line the carets
 *  of offsets in order never go back (`sign`: the side they go to). */
export function expectCaretsInOrder(doc: VDTDocument, from: number, to: number, sign: 1 | -1): void {
  let before: Stop | undefined;
  for (let offset = from; offset <= to; offset++) {
    const stop = stopAt(doc, offset);
    if (before && before.line === stop.line) {
      expect((stop.at - before.at) * sign, `offset ${offset} goes back on its line`).toBeGreaterThanOrEqual(-1e-6);
    }
    before = stop;
  }
}
