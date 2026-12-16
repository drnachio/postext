// Fixed-layout (pre-paginated) rendition: every printed page of the book
// becomes one XHTML content document that reproduces it with real text,
// from the same markup the HTML renderer gives the Sandbox.
//
//   OEBPS/pages/page-0001.xhtml …   one per page, viewport = page size
//   OEBPS/pages/cover.xhtml          when a cover picture is given
//   OEBPS/styles/fixed.css           @font-face + the text reset
//   OEBPS/fonts/…, OEBPS/images/…    shared assets (shared/assets.ts)

import {
  anchoredResourceIds,
  canonicalLocaleTag,
  directionOf,
  HTML_TEXT_RESET,
  pageComics,
  renderToHtmlIndexed,
} from 'postext';
import type { ExerciseData, VDTDocument, VDTPage } from 'postext';
import type {
  EpubItem,
  EpubLandmark,
  EpubNavList,
  EpubPageTarget,
  EpubPublication,
  EpubSource,
  EpubSpineEntry,
  RenderToEpubOptions,
} from '../types.js';
import { defaultAccessibility } from '../shared/accessibility.js';
import { fontAssets, imageAssets, pageProgressionOf, remoteVideoItems, videoAssets } from '../shared/assets.js';
import { decodeEntities, escapeAttr, escapeXml, htmlToXhtml, xhtmlDocument, xmlId } from '../shared/xml.js';
import { videoScriptItem, VIDEO_SCRIPT_HREF, withVideoScript } from '../shared/videoScript.js';
import { exerciseDataScript, exerciseScriptItem, EXERCISE_SCRIPT_HREF, staticKeyHtml, withExerciseScript } from '../shared/exerciseScript.js';
import { listNavType, navStrings } from '../package/strings.js';
import { fontUses, missingFaces, type FontUse } from './fontUse.js';
import { contentsRows, headingTitle, nestOutline, pageHeadings, partTitle, type OutlineEntry } from './outline.js';
import { comicDirectionOf, kindlePanelMarkup, regionNavItem, type ComicPagePlan } from './regions.js';

/** Directory of the page documents, relative to the package document. */
const PAGES_DIR = 'pages/';
const STYLESHEET_HREF = 'styles/fixed.css';

/** CSS px per inch: the viewport is the page at its CSS size. */
const CSS_DPI = 96;

/** The engine's text reset without `direction`, which EPUB style sheets
 *  must not set: the page box takes a `dir` attribute instead, the
 *  document's direction (`pageDir`). */
const TEXT_RESET = HTML_TEXT_RESET.replace(/(?:^|;)direction:[^;]*;?/, ';').replace(/^;/, '');

/** One printed page on its way to a content document. */
interface PagePlan {
  doc: VDTDocument;
  /** Its index in the input. */
  docIndex: number;
  page: VDTPage;
  /** Physical page index in the book (0 = first page). */
  bookIndex: number;
  file: string;
  /** Renderer markup with the outline anchors added. */
  html: string;
  /** Ids the page's markup sets (as XHTML will have them). */
  ids: string[];
  /** Outline entries that start on this page. */
  outline: OutlineEntry[];
  lang: string;
  /** The page's comic markup (`page.comic`), as the renderer gave it. */
  comicHtml?: string;
  /** The exercises the page shows (#1231), and what their answers are
   *  kept under. */
  exercises?: { data: ExerciseData; storageKey: string };
}

/** The outer box of an exercise as the renderer marks it (#1230): its id,
 *  whether another part follows, and its geometry. */
const EXERCISE_BOX_RE = /<div class="pt-ex-box" data-pt-box="(\d+)" data-pt-ex="\1" data-pt-exercise="\1"(?: data-pt-part="\d+")?( data-pt-continued="")? style="position:absolute;left:([-\d.e]+)px;top:([-\d.e]+)px;width:([-\d.e]+)px;height:([-\d.e]+)px;[^"]*"><\/div>/g;

/** The exercises on a page's markup (#1231): their records, and the answer
 *  key of each under its box's last part for a reader with no script. */
function pageExercises(html: string, data: ExerciseData | undefined): { html: string; data?: ExerciseData } {
  if (!data || !html.includes('data-pt-ex=')) return { html };
  const ids = new Set([...html.matchAll(/data-pt-ex="(\d+)"/g)].map((m) => Number(m[1])));
  const records = data.exercises.filter((r) => ids.has(r.id));
  if (records.length === 0) return { html };
  const byId = new Map(records.map((r) => [r.id, r]));
  const size = num(data.bodyPx * 0.7);
  const out = data.keys === 'omit'
    ? html
    : html.replace(EXERCISE_BOX_RE, (box: string, id: string, continued: string | undefined, x: string, y: string, w: string, h: string) => {
      const record = byId.get(Number(id));
      if (!record || continued) return box;
      const top = num(Number(y) + Number(h));
      return box + staticKeyHtml(record, data.words.showSolution,
        ` style="position:absolute;left:${x}px;top:${top}px;width:${w}px;z-index:2;font:400 ${size}px/1.3 sans-serif;background:#fff;"`);
    });
  return { html: out, data: { ...data, exercises: records } };
}

/** The book language of a document: its configured locale, else the
 *  hyphenation one, else the book's. */
function docLanguage(doc: VDTDocument, fallback: string): string {
  const c = doc.config as { locale?: string; bodyText?: { hyphenation?: { tag?: string; locale?: string } } };
  return canonicalLocaleTag(c.locale) ?? canonicalLocaleTag(c.bodyText?.hyphenation?.tag) ?? fallback;
}

/** Whether any line of the documents sets a formula. */
function hasMath(docs: readonly VDTDocument[]): boolean {
  return docs.some((d) => d.pages.some((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]
    .some((b) => b.lines.some((l) => l.segments?.some((s) => s.mathRender !== undefined)))));
}

/** The trimmed page in CSS px: the viewport, and the scale and offset that
 *  map the renderer's page (VDT px at the page dpi, with the cut-line
 *  margin when the layout has one) onto it. */
function pageGeometry(doc: VDTDocument, page: VDTPage): { width: number; height: number; scale: number; offset: number } {
  const offset = doc.trimOffset > 0 ? doc.trimOffset : 0;
  const trimW = page.width - 2 * offset;
  const trimH = page.height - 2 * offset;
  const dpi = doc.config.page.dpi || CSS_DPI;
  const width = Math.max(1, Math.round((trimW * CSS_DPI) / dpi));
  const scale = width / trimW;
  const height = Math.max(1, Math.round(trimH * scale));
  return { width, height, scale, offset };
}

/** The direction of a page box: the one the renderer's root declares
 *  (#379). The word boxes of a right-to-left line resolve their neutrals —
 *  a comma, a bracket, a full stop — in it, so the page must not run left
 *  to right whatever its language. */
const pageDir = (doc: VDTDocument): 'ltr' | 'rtl' => (doc.config.direction === 'rtl' ? 'rtl' : 'ltr');

const num = (v: number): string => String(Math.round(v * 10000) / 10000);

/** A link over a row of the printed contents to the page it lists (the
 *  row's text stays as the page prints it; the link is named after it). */
const rowLink = (href: string, label: string, b: { x: number; y: number; width: number; height: number }): string =>
  `<a class="pt-toc-link" href="${escapeAttr(href)}" aria-label="${escapeAttr(label)}" ` +
  `style="position:absolute;left:${num(b.x)}px;top:${num(b.y)}px;width:${num(b.width)}px;height:${num(b.height)}px;z-index:1;"></a>`;

/** A zero-size anchor at a point of the page (an outline target). */
const anchorAt = (id: string, x: number, y: number): string =>
  `<span id="${escapeAttr(id)}" style="position:absolute;left:${num(x)}px;top:${num(y)}px;width:0;height:0;"></span>`;

/** Markup with every id it sets (and every `url(#…)` reference to one)
 *  suffixed: a copy of a page's comic that lives on the same page. */
function withIdSuffix(html: string, suffix: string): string {
  return html
    .replace(/\sid="([^"]*)"/g, (_, id: string) => ` id="${id}${suffix}"`)
    .replace(/url\(#([^)]+)\)/g, (_, id: string) => `url(#${id}${suffix})`);
}

/** The HTML player attributes no EPUB schema knows (`controlslist`, the
 *  Remote Playback and Picture-in-Picture switches) dropped: EPUBCheck
 *  rejects them, and reading systems offer their own controls. */
export function epubVideoMarkup(html: string): string {
  if (!html.includes('<video')) return html;
  return html.replace(/<video\b[^>]*>/g, (tag) => tag.replace(/\s(?:controlslist|disablepictureinpicture|disableremoteplayback)="[^"]*"/g, ''));
}

/** Build the publication of a fixed-layout EPUB: one content document per
 *  printed page, with real text. */
export async function buildFixedPublication(docs: EpubSource, options: RenderToEpubOptions): Promise<EpubPublication> {
  const { metadata, onWarning, onProgress, signal } = options;
  const strings = navStrings(metadata.language);
  // A book of comic pages turns its pages the way they read (a manga
  // right to left in any language); other books follow their binding.
  const progression = comicDirectionOf(docs) ?? pageProgressionOf(docs);

  // Fonts and pictures first: the pages link to their files.
  const fonts = fontAssets(options.fonts ?? []);
  const images = await imageAssets(docs, options.resourceBytes, onWarning, options);
  const videos = await videoAssets(docs, options.resourceBytes);
  signal?.throwIfAborted();
  const imageItems = [...images.items, ...videos.items, ...remoteVideoItems(docs, videos)];
  onProgress?.({ phase: 'resources', done: fonts.items.length + imageItems.length, total: fonts.items.length + imageItems.length });

  // Pass 1: render every page and learn where each id lives, so a link can
  // go to the page file that holds its target.
  const totalPages = docs.reduce((n, d) => n + d.pages.length, 0);
  const pad = Math.max(4, String(totalPages).length);
  const refTargets = new Set(docs.flatMap((d) => [...anchoredResourceIds(d)]));
  const imageUrl = Object.assign((fileId: string) => {
    const href = images.hrefOf(fileId);
    return href ? `../${href}` : undefined;
  }, { singleInk: false });
  const videoUrl = (fileId: string) => {
    const href = videos.hrefOf(fileId);
    return href ? `../${href}` : undefined;
  };
  const plans: PagePlan[] = [];
  const fileOfId = new Map<string, string>();
  /** The rows of the lists of resources (#1949), with the file they are
   *  printed in. */
  const listRows: { type: string; label: string; pageIndex: number; file: string }[] = [];
  let bookIndex = 0;
  // What a reader's answers are kept under: the book, and the document.
  const bookKey = `pt-ex:${metadata.identifier ?? `${metadata.title}:${metadata.language}`}`;
  for (const [docIndex, doc] of docs.entries()) {
    const lang = docLanguage(doc, metadata.language);
    // Videos (#454): a self-hosted file plays in the reader's player; a
    // YouTube or Vimeo one is its poster linked to the video (an EPUB may
    // not embed a web page's player: EPUBCheck RSC-006).
    const rendered = renderToHtmlIndexed(doc, {
      resourceImageUrl: imageUrl,
      resourceVideoUrl: videoUrl,
      videos: { files: 'player', streams: 'poster', hls: 'poster' },
      singleInk: false,
      output: options.linkOutput ?? 'epub',
      refTargets: [...refTargets],
    });
    // A heading cut across pages is listed once, where it starts.
    const seenHeadings = new Set<string>();
    for (const [i, page] of doc.pages.entries()) {
      const file = `page-${String(bookIndex + 1).padStart(pad, '0')}.xhtml`;
      let html = epubVideoMarkup(rendered.pages[i]?.innerHtml ?? '');
      const outline: OutlineEntry[] = [];
      const part = partTitle(page);
      if (part) outline.push({ title: part, level: 0, file });
      // An anchor at each listed heading, the target of its TOC entry.
      for (const [h, block] of pageHeadings(doc, page, seenHeadings).entries()) {
        const title = headingTitle(block);
        if (!title) continue;
        const anchorId = `h-${bookIndex + 1}-${h + 1}`;
        const wrapper = `<div class="pt-block" data-block-id="${escapeAttr(block.id)}"`;
        const at = html.indexOf(wrapper);
        if (at >= 0) html = html.slice(0, at) + anchorAt(anchorId, block.bbox.x, block.bbox.y) + html.slice(at);
        outline.push({ title, level: block.headingLevel ?? 1, file, ...(at >= 0 ? { anchorId } : {}) });
      }
      // The rows of the printed contents link to their pages, as in the PDF.
      for (const row of contentsRows(page)) {
        // A row of a list of resources (#1949) joins its list in the
        // navigation document too.
        const list = row.block.tocEntry?.list;
        if (list !== undefined && row.block.tocEntry?.resourceId !== undefined && row.label) listRows.push({ type: list, label: row.label, pageIndex: row.pageIndex, file });
        const wrapper = `<div class="pt-block" data-block-id="${escapeAttr(row.block.id)}" style="display:contents;">`;
        const at = html.indexOf(wrapper);
        if (at < 0 || !row.label) continue;
        const end = at + wrapper.length;
        html = html.slice(0, end) + rowLink(`#pt-p-${row.pageIndex}`, row.label, row.block.bbox) + html.slice(end);
      }
      const pageId = `pt-p-${(doc.pageIndexOffset ?? 0) + page.index}`;
      const ids = [pageId, ...[...html.matchAll(/\sid="([^"]*)"/g)].map((m) => xmlId(decodeEntities(m[1]!)))];
      for (const id of ids) if (!fileOfId.has(id)) fileOfId.set(id, file);
      const comicHtml = rendered.pages[i]?.comicHtml;
      const ex = pageExercises(html, rendered.exercises);
      html = ex.html;
      plans.push({
        doc, docIndex, page, bookIndex, file, html, ids, outline, lang,
        ...(comicHtml ? { comicHtml } : {}),
        ...(ex.data ? { exercises: { data: ex.data, storageKey: `${bookKey}:${docIndex}` } } : {}),
      });
      bookIndex++;
    }
    signal?.throwIfAborted();
  }

  // Kindle Panel View (opt-in): tap targets over the panels of comic pages.
  const kindle = options.kindlePanelView === true && plans.some((p) => p.page.comic);
  const comicPlans: ComicPagePlan[] = [];

  // Pass 2: the content documents.
  const css =
    `@charset "UTF-8";\n` +
    fonts.css +
    `html, body { margin: 0; padding: 0; overflow: hidden; }\n` +
    `body { position: relative; }\n` +
    `.pt-page { position: absolute; left: 0; top: 0; overflow: hidden; transform-origin: 0 0; ${TEXT_RESET} }\n` +
    `.pt-cover { display: block; width: 100%; height: 100%; object-fit: contain; }\n` +
    (kindle ? `.target-mag-parent { display: none; }\n` : '');
  const pageItems: EpubItem[] = [];
  const spine: EpubSpineEntry[] = [];
  const pageList: EpubPageTarget[] = [];
  const uses: FontUse[] = [];
  let describedImages = true;
  let scripted = false;
  let exercisesScripted = false;
  for (const [n, plan] of plans.entries()) {
    const { doc, page, file } = plan;
    const geo = pageGeometry(doc, page);
    const styles: string[] = [];
    const ids = new Set<string>([plan.ids[0]!]);
    const body = htmlToXhtml(plan.html, {
      ids,
      hoistStyle: (s) => styles.push(s),
      rewriteHref: (href) => {
        if (!href.startsWith('#')) return href;
        const target = fileOfId.get(href.slice(1));
        if (!target) return undefined;
        return target === file ? href : `${target}${href}`;
      },
    });
    for (const img of body.matchAll(/<img\s[^>]*>/g)) {
      if (!/\srole="presentation"/.test(img[0]) && /\salt=""/.test(img[0])) describedImages = false;
    }
    uses.push(...fontUses(plan.html));
    const background = page.background ?? doc.config.page.backgroundColor?.hex;
    const bg = background && background !== 'transparent' ? `background:${background};` : '';
    const pageStyle =
      `width:${num(page.width)}px;height:${num(page.height)}px;${bg}` +
      `transform:scale(${num(geo.scale)})${geo.offset ? ` translate(-${num(geo.offset)}px,-${num(geo.offset)}px)` : ''};`;
    let magnify = '';
    const comics = pageComics(page);
    if (comics.length > 0) comicPlans.push({ href: `${PAGES_DIR}${file}`, comics, geo });
    if (page.comic && kindle && plan.comicHtml) {
      const comicHtml = plan.comicHtml;
      const raw = kindlePanelMarkup(page, geo, (suffix) => withIdSuffix(comicHtml, suffix));
      magnify = htmlToXhtml(raw, { ids, hoistStyle: (s) => styles.push(s) });
    }
    const label = page.explicitPageLabel ? page.pageLabel : (page.pageLabel || String(plan.bookIndex + 1));
    // A page with videos to coordinate links the playback script (#507);
    // one with exercises, the exercise script and their records (#1231).
    const exerciseData = plan.exercises ? exerciseDataScript(plan.exercises.data, plan.exercises.storageKey) : '';
    const pageIdentityAttrs = ` data-page-label="${escapeAttr(label)}"${page.id ? ` data-page-id="${escapeAttr(page.id)}"` : ''}`;
    const xhtml = withExerciseScript(withVideoScript(xhtmlDocument({
      lang: plan.lang,
      dir: directionOf(plan.lang),
      title: label ? `${metadata.title} (${label})` : metadata.title,
      head:
        `<meta name="viewport" content="width=${geo.width}, height=${geo.height}"/>\n` +
        `<link rel="stylesheet" type="text/css" href="../${STYLESHEET_HREF}"/>\n` +
        (styles.length ? `<style>${escapeXml(styles.join('\n'))}</style>\n` : ''),
      bodyAttrs: ` style="width:${geo.width}px;height:${geo.height}px;${bg}"`,
      body: `<div class="pt-page" id="${escapeAttr(plan.ids[0]!)}" dir="${pageDir(doc)}" style="${pageStyle}"${pageIdentityAttrs}>${body}${exerciseData}</div>${magnify}`,
    }), `../${VIDEO_SCRIPT_HREF}`), `../${EXERCISE_SCRIPT_HREF}`);
    if (xhtml.includes(`${VIDEO_SCRIPT_HREF}"`)) scripted = true;
    if (exerciseData) exercisesScripted = true;
    const id = file.replace(/\.xhtml$/, '');
    pageItems.push({ id, href: `${PAGES_DIR}${file}`, mediaType: 'application/xhtml+xml', data: xhtml });
    // A left-bound book's first page is a recto on the right; a right-bound
    // book's, on the left. An excerpt starting on a verso (`pageIndexOffset`
    // odd) keeps each page on the side its mirrored margins were laid out for.
    const physicalIndex = (plan.doc.pageIndexOffset ?? 0) > 0
      ? (plan.doc.pageIndexOffset ?? 0) + page.index
      : plan.bookIndex;
    const recto = physicalIndex % 2 === 0;
    const right = progression === 'rtl' ? !recto : recto;
    // The two pages of a spread template (#861) are shown side by side
    // whatever the device's orientation (`rendition:spread-both`).
    spine.push({ idref: id, doc: plan.docIndex, properties: [right ? 'page-spread-right' : 'page-spread-left', ...(page.composed?.spread ? ['rendition:spread-both'] : [])] });
    if (label !== '') pageList.push({ label, href: `${PAGES_DIR}${file}` });
    onProgress?.({ phase: 'documents', done: n + 1, total: plans.length });
    if (n % 16 === 15) signal?.throwIfAborted();
  }
  for (const miss of missingFaces(uses, (options.fonts ?? []).filter((f) => f.redistributable !== false))) {
    onWarning?.({ kind: 'missingFont', ...miss });
  }

  // The cover: the given picture on a page of its own, else the first page
  // (a picture of that page is kept as the cover image only).
  const items: EpubItem[] = [];
  const landmarks: EpubLandmark[] = [];
  const first = plans[0];
  const firstGeo = first ? pageGeometry(first.doc, first.page) : { width: 600, height: 800 };
  const coverExt = options.cover && { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp', 'image/svg+xml': 'svg' }[options.cover.mediaType];
  if (options.cover) {
    items.push({ id: 'cover-image', href: `images/cover.${coverExt}`, mediaType: options.cover.mediaType, data: options.cover.bytes, properties: ['cover-image'] });
  }
  if (options.cover && !options.cover.showsFirstPage) {
    const alt = options.cover.alt ?? metadata.title;
    items.push({
      id: 'cover',
      href: `${PAGES_DIR}cover.xhtml`,
      mediaType: 'application/xhtml+xml',
      data: xhtmlDocument({
        lang: metadata.language,
        dir: directionOf(metadata.language),
        title: metadata.title,
        head:
          `<meta name="viewport" content="width=${firstGeo.width}, height=${firstGeo.height}"/>\n` +
          `<link rel="stylesheet" type="text/css" href="../${STYLESHEET_HREF}"/>\n`,
        bodyAttrs: ` epub:type="cover" style="width:${firstGeo.width}px;height:${firstGeo.height}px;"`,
        body: `<img class="pt-cover" src="../images/cover.${coverExt}" alt="${escapeAttr(alt)}"/>`,
      }),
    });
    spine.unshift({ idref: 'cover', properties: ['rendition:page-spread-center'] });
    landmarks.push({ type: 'cover', label: strings.cover, href: `${PAGES_DIR}cover.xhtml` });
  } else if (first) {
    landmarks.push({ type: 'cover', label: strings.cover, href: `${PAGES_DIR}${first.file}` });
  }
  // (A list of figures is no contents, #1949.)
  const tocPage = plans.find((p) => [...p.page.columns.flatMap((c) => c.blocks)].some((b) => (b.tocEntry !== undefined && b.tocEntry.list === undefined) || b.tocPart !== undefined));
  if (tocPage) landmarks.push({ type: 'toc', label: strings.contents, href: `${PAGES_DIR}${tocPage.file}` });
  // The lists of illustrations, tables and videos: a landmark at the first
  // page of each, and its rows in the navigation document, each leading to
  // the page its figure is on.
  const lists: EpubNavList[] = [];
  for (const row of listRows) {
    const kind = listNavType(row.type);
    if (!kind) continue;
    let list = lists.find((l) => l.type === kind);
    if (!list) {
      list = { type: kind, label: strings[kind], items: [] };
      lists.push(list);
      landmarks.push({ type: kind, label: strings[kind], href: `${PAGES_DIR}${row.file}` });
    }
    const target = fileOfId.get(`pt-p-${row.pageIndex}`);
    if (target) list.items.push({ label: row.label, href: `${PAGES_DIR}${target}#pt-p-${row.pageIndex}` });
  }
  const outline = plans.flatMap((p) => p.outline);
  const bodyStart = outline.find((e) => e.level >= 1);
  if (bodyStart || first) {
    const target = bodyStart ? `${PAGES_DIR}${bodyStart.file}${bodyStart.anchorId ? `#${bodyStart.anchorId}` : ''}` : `${PAGES_DIR}${first!.file}`;
    landmarks.push({ type: 'bodymatter', label: strings.bodymatter, href: target });
  }

  // Region-based navigation of the comic pages: panels in reading order,
  // their balloons in them.
  const regions = regionNavItem(comicPlans, metadata.language, metadata.title);
  if (regions) items.push(regions);

  items.push({ id: 'style', href: STYLESHEET_HREF, mediaType: 'text/css', data: css });
  items.push(...fonts.items, ...imageItems, ...pageItems);
  if (scripted) items.push(videoScriptItem());
  if (exercisesScripted) items.push(exerciseScriptItem());
  const toc = nestOutline(outline, PAGES_DIR);
  const hasImages = imageItems.length > 0 || options.cover !== undefined;
  return {
    layout: 'fixed',
    metadata,
    items,
    spine,
    toc,
    pageList,
    landmarks,
    ...(lists.length > 0 ? { lists } : {}),
    pageProgression: progression,
    // Manga: Kindle reads the page progression from the writing mode.
    ...(comicPlans.length > 0 && progression === 'rtl' && !docs.some((d) => d.config.layout.writingMode === 'vertical-rl') ? { writingMode: 'horizontal-rl' as const } : {}),
    ...(kindle ? { kindle: { comic: true as const, originalResolution: { width: firstGeo.width, height: firstGeo.height }, regionMagnification: true } } : {}),
    fixed: { spread: 'landscape', orientation: 'auto', viewport: { width: firstGeo.width, height: firstGeo.height } },
    accessibility: defaultAccessibility({
      layout: 'fixed',
      hasImages,
      hasMath: hasMath(docs),
      imagesDescribed: describedImages,
      hasPageList: pageList.length > 0,
      hasToc: toc.length > 0,
      hasTables: docs.some((d) => d.blocks.some((b) => b.resourceBlock?.kind === 'table')),
    }),
  };
}
