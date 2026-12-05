// The page the checks of #1793 drive: a book shown by its openings.
// `?doc=latin`: bound on the left, two columns. `?doc=vertical`: a
// vertical Japanese book bound on the right. `?caret=1`: with a caret.
// `?offset=1`: the document starts on a verso of its book.
import { buildDocument, caretAt, caretRect, type PostextConfig } from 'postext';
import { createViewer } from '../src/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const query = new URLSearchParams(location.search);
const which = query.get('doc') ?? 'latin';

const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const JA = '吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。';
const repeat = (text: string, n: number) => Array.from({ length: n }, (_, i) => [`${i + 1}. ${text}`, '']).flat();

const documents: Record<string, { md: string; config: PostextConfig }> = {
  latin: {
    md: ['# The apiary', '', ...repeat(PARA, 34)].join('\n'),
    config: {
      locale: 'en',
      page: { width: pt(300), height: pt(420), margins: { top: pt(36), bottom: pt(36), left: pt(40), right: pt(40) } },
      layout: { layoutType: 'double' },
      bodyText: { fontSize: pt(9), lineHeight: pt(13), textAlign: 'justify' },
      headings: { balancing: { enabled: false } },
    },
  },
  vertical: {
    md: repeat(JA, 40).join('\n'),
    config: {
      locale: 'ja',
      page: { width: pt(300), height: pt(420), binding: 'right', margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
      bodyText: { fontSize: pt(10), lineHeight: pt(18), textAlign: 'justify' },
      layout: { writingMode: 'vertical-rl' },
    },
  },
};
const { md, config } = documents[which]!;
const offset = Number(query.get('offset') ?? 0);
const doc = buildDocument({ markdown: md, ...(offset ? { continuation: { pageIndexOffset: offset } } : {}) }, config);
const log: { type: string; event: Record<string, unknown> }[] = [];
const viewer = createViewer(document.getElementById('viewer')!, { document: doc, markdown: md, spread: 'facing', ...(query.get('caret') ? { caret: true } : {}) });
for (const type of ['render', 'select', 'selectionchange', 'caretchange', 'click', 'pagechange', 'zoomchange'] as const) {
  viewer.on(type, (event) => log.push({ type, event: { ...(event as object), originalEvent: undefined } }));
}

/** A point of a page on text, near the shares of its width and height
 *  given, on the screen, and the place in the text a press there takes. */
const point = (pageIndex: number, fx: number, fy: number) => {
  const page = viewer.document.pages[pageIndex]!;
  // The nearest point with text under it, looking round in rings.
  for (let d = 0; d < 400; d += 6) {
    for (let k = -d; k <= d; k += 6) {
      for (const [dx, dy] of d ? [[k, -d], [k, d], [-d, k], [d, k]] : [[0, 0]]) {
        const [x, y] = [page.width * fx + dx!, page.height * fy + dy!];
        const hit = caretAt(viewer.document, pageIndex, x, y);
        if (hit && hit.chapter === undefined) return { ...viewer.pageToClient(pageIndex, x, y)!, offset: hit.offset };
      }
    }
  }
  throw new Error(`no text near ${fx}, ${fy} of page ${pageIndex}`);
};
/** The page a place of the text is on. */
const pageOf = (at: number) => caretRect(viewer.document, at)?.pageIndex ?? -1;
const boxes = () => [...document.querySelectorAll<HTMLElement>('.pv-page')].map((el) => {
  const r = el.getBoundingClientRect();
  return { x: r.x, y: r.y + document.querySelector('.pv-scroll')!.scrollTop, width: r.width, height: r.height, side: el.dataset.side ?? null };
});
Object.assign(window, { e2e: { viewer, log, point, pageOf, boxes, pages: doc.pages.length, binding: doc.binding ?? 'left', md } });
