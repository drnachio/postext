// The page the caret checks drive (#1790): a viewer with `caret: true`
// over a document chosen by `?doc=`: two justified columns of Latin text,
// a vertical Japanese page with ruby, or a right-to-left Arabic page.
import { buildDocument, caretRect, flowRectToPage, type CaretAffinity, type PostextConfig } from 'postext';
import { createViewer } from '../src/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const which = new URLSearchParams(location.search).get('doc') ?? 'latin';

const PARA = 'The keeper walked the hives at dawn, lifting **each lid** with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const JA = '吾輩は:ruby[猫]{rt="ねこ"}である。名前はまだ無い。どこで生れたかとんと:ruby[見当]{rt="けんとう"}がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。';
const AR = 'كان النحال يمشي بين الخلايا عند الفجر ويرفع كل غطاء بعناية ويقرأ الإطارات بحثا عن الحضنة والعسل والملكة ثم يعود إلى بيته قبل أن تشتد الشمس';
const repeat = (text: string, n: number) => Array.from({ length: n }, () => [text, '']).flat();

const documents: Record<string, { md: string; config: PostextConfig }> = {
  latin: {
    md: ['# The apiary', '', ...repeat(PARA, 30)].join('\n'),
    config: {
      locale: 'en',
      page: { width: pt(420), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
      layout: { layoutType: 'double' },
      bodyText: { fontSize: pt(10), lineHeight: pt(14), textAlign: 'justify' },
      headings: { balancing: { enabled: false } },
    },
  },
  vertical: {
    md: repeat(JA, 10).join('\n'),
    config: {
      locale: 'ja',
      page: { width: pt(300), height: pt(420), margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
      bodyText: { fontSize: pt(10), lineHeight: pt(18), textAlign: 'justify' },
      layout: { writingMode: 'vertical-rl' },
    },
  },
  arabic: {
    md: repeat(AR, 8).join('\n'),
    config: {
      locale: 'ar',
      direction: 'rtl',
      page: { width: pt(300), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
      bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
    },
  },
};
const { md, config } = documents[which]!;
const doc = buildDocument({ markdown: md }, config);
const log: { type: string; event: unknown }[] = [];
const viewer = createViewer(document.getElementById('viewer')!, { document: doc, markdown: md, caret: true });
for (const type of ['caretchange', 'selectionchange', 'select', 'click', 'render'] as const) {
  viewer.on(type, (event) => log.push({ type, event: type === 'click' ? { ...event, originalEvent: undefined } : event }));
}

/** The middle of the caret at `offset`, in viewport px, and its line. */
function clientOf(offset: number, affinity: CaretAffinity = 'downstream') {
  const r = caretRect(viewer.document, offset, { affinity });
  if (!r) throw new Error(`no caret at ${offset}`);
  const at = viewer.pageToClient(r.pageIndex, (r.from.x + r.to.x) / 2, (r.from.y + r.to.y) / 2)!;
  return { ...at, rect: r };
}
/** Where the caret is drawn now (sheet px), and where on the screen. */
function caret() {
  const c = viewer.caret;
  if (!c) return null;
  const el = document.querySelector<HTMLElement>('.pv-caret');
  const box = el?.getBoundingClientRect();
  return { ...c, rect: caretRect(viewer.document, c.focus, { affinity: c.affinity }), box: box ? { x: box.x, y: box.y, width: box.width, height: box.height } : null };
}
/** The columns of a page that hold text, on the sheet. */
const columns = (pageIndex: number) => {
  const page = viewer.document.pages[pageIndex]!;
  return page.columns.filter((c) => c.blocks.length > 0).map((c) => flowRectToPage(page, c.bbox));
};
/** The paragraph that holds an offset. */
const blockOf = (offset: number) => {
  const b = viewer.document.blocks.find((x) => x.lines.length > 0 && x.sourceStart !== undefined && offset >= x.sourceStart && offset <= x.sourceEnd!)!;
  return { start: b.sourceStart!, end: b.sourceEnd! };
};
Object.assign(window, { e2e: { viewer, log, md, doc, clientOf, caret, columns, blockOf, pages: doc.pages.length } });
