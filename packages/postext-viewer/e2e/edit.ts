// The page the writing checks drive (#1791): a page editor (the viewer
// with `editable`, a layout worker, `applyEdit` and a history) over a
// short text, or over the guide's first chapter (`?doc=guide`).
// `?surface=element` takes the text through the editable element where
// the browser has an EditContext too; `?composition=commit` tells a
// composition by its end alone; `?layout=page` lays out on the page.
import { buildDocument, caretRect, parseMarkdown, type CaretAffinity, type PostextConfig, type Resource } from 'postext';
import { bandCaretTitles } from 'postext/geometry';
import { createPageEditor } from '../src/editor/index.js';

const q = new URLSearchParams(location.search);
const pt = (value: number) => ({ value, unit: 'pt' as const });

const SHORT = [
  '# The apiary',
  '',
  'The keeper walked the hives at dawn, lifting **each lid** with care and reading the frames for brood, honey and the queen. First paragraph ends here.',
  '',
  'Second paragraph, with words to select and a line or two of its own to break across the measure of the page.',
  '',
  '- one',
  '- two',
  '',
  'Last paragraph.',
].join('\n');

let markdown = SHORT;
let resources: Resource[] | undefined;
let config: PostextConfig = {
  locale: 'en',
  page: { width: pt(420), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
  bodyText: { fontSize: pt(11), lineHeight: pt(15), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
};
if (q.get('doc') === 'guide') {
  const [{ DEFAULT_MARKDOWN_EN }, { sampleChapterTexts }, { createPostextGuideConfig }, { buildDefaultResources }] = await Promise.all([
    import('../../postext-sandbox/src/defaultMarkdown/en.js'),
    import('../../postext-sandbox/src/book/chapterOps.js'),
    import('../../postext-sandbox/src/context/guideConfig.js'),
    import('../../postext-sandbox/src/defaultResources/index.js'),
  ]);
  // The first chapter of running text: past the cover and the contents.
  const chapters = sampleChapterTexts(DEFAULT_MARKDOWN_EN);
  // Or the chapter that holds the words `?holds=` asks for.
  const holds = q.get('holds');
  markdown = chapters.find((c) => (holds ? c.includes(holds) : c.split(/\s+/).length > 600))!;
  config = createPostextGuideConfig('en');
  resources = await buildDefaultResources('en');
}

const layouts: number[] = [];
/** The texts the font resolver was asked files for. */
const fontAsks: string[] = [];
const editor = await createPageEditor(document.getElementById('viewer')!, {
  markdown,
  config,
  ...(resources ? { resources } : {}),
  ...(q.get('layout') === 'page' ? { layout: (content, cfg) => buildDocument(content, cfg) } : {}),
  fonts: {
    resolve: (_family, _weight, _style, request) => {
      fontAsks.push(request.text);
      return null;
    },
  },
  onEdit: (e) => (window as unknown as { refuse?: (e: unknown) => void }).refuse?.(e),
  viewer: {
    inputSurface: q.get('surface') === 'element' ? 'element' : 'auto',
    composition: q.get('composition') === 'commit' ? 'commit' : 'steps',
  },
});
const viewer = editor.viewer;
const log: { type: string; event: unknown }[] = [];
const edits: { inputType: string; range: [number, number]; text?: string; composing: boolean; pending: boolean }[] = [];
const changes: string[] = [];
viewer.on('render', (event) => log.push({ type: 'render', event }));
viewer.on('edit', (e) => edits.push({ inputType: e.inputType, range: [e.range.start, e.range.end], ...(e.text !== undefined ? { text: e.text } : {}), composing: e.composing, pending: e.pending }));
editor.on('change', (e) => changes.push(e.inputType));
editor.on('layout', () => layouts.push(performance.now()));
editor.on('error', (e) => console.error('layout failed', e.error));

/** The middle of the caret at `offset` of the text the pages show, in
 *  viewport px. */
function clientOf(offset: number, affinity: CaretAffinity = 'downstream') {
  const r = caretRect(viewer.document, offset, { affinity });
  if (!r) throw new Error(`no caret at ${offset}`);
  return viewer.pageToClient(r.pageIndex, (r.from.x + r.to.x) / 2, (r.from.y + r.to.y) / 2)!;
}
/** The blocks of the text as they read. */
const blocks = () => parseMarkdown(editor.markdown, { editing: true }).map((b) => `${b.type === 'heading' ? 'h' : b.type === 'listItem' ? 'li' : b.type === 'paragraph' ? 'p' : b.type}: ${b.text}`);
/** What the input surface holds: its kind, its text and its selection. */
function surface() {
  const el = viewer.element.querySelector('.pv-input') as (HTMLElement & { editContext?: { text: string; selectionStart: number; selectionEnd: number } }) | null;
  if (!el) return null;
  const context = el.editContext ?? null;
  const selection = document.getSelection();
  return {
    kind: context ? 'context' : 'element',
    focused: document.activeElement === el,
    text: context ? context.text : el.textContent ?? '',
    start: context ? context.selectionStart : selection && el.contains(selection.anchorNode) ? Math.min(selection.anchorOffset, selection.focusOffset) : -1,
    end: context ? context.selectionEnd : selection && el.contains(selection.anchorNode) ? Math.max(selection.anchorOffset, selection.focusOffset) : -1,
    box: el.getBoundingClientRect().toJSON(),
  };
}
/** The box of the title a design paints for the heading that holds
 *  `offset` (a chapter opener's band), in viewport px. */
function titleBox(offset: number) {
  const drawn = bandCaretTitles(viewer.document).find((t) => t.heading && offset >= t.title.sourceStart! && offset <= t.title.sourceEnd!);
  if (!drawn) return null;
  const { x, y, width, height } = drawn.title.bbox;
  const a = viewer.pageToClient(drawn.pageIndex, x, y)!;
  const b = viewer.pageToClient(drawn.pageIndex, x + width, y + height)!;
  return { left: a.x, top: a.y, right: b.x, bottom: b.y, start: drawn.title.sourceStart!, end: drawn.title.sourceEnd!, lines: drawn.title.lines.length };
}
Object.assign(window, {
  e2e: {
    editor, viewer, log, edits, changes, layouts, fontAsks, clientOf, blocks, surface, titleBox,
    get md() { return editor.markdown; },
    get shown() { return viewer.markdown; },
    at: (text: string, from = 0) => editor.markdown.indexOf(text, from),
  },
});
