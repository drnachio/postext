// Reflowable rendition (#396): the book as semantic XHTML, one content
// document per chapter (and per part opener), styled by a stylesheet
// derived from the configuration, with print page equivalence.
//
//   walk.ts   the laid-out pages back to a semantic model, in reading order
//   inline.ts lines back to running text (joined, de-hyphenated)
//   xhtml.ts  the model as EPUB 3 content documents
//   css.ts    the stylesheet

import type {
  EpubAccessibility,
  EpubItem,
  EpubLandmark,
  EpubNavList,
  EpubNavPoint,
  EpubPublication,
  EpubSource,
  EpubSpineEntry,
  EpubWarning,
  RenderToEpubOptions,
} from '../types.js';
import { fontAssets, imageAssets, pageProgressionOf, remoteVideoItems, videoAssets } from '../shared/assets.js';
import { videoScriptItem, VIDEO_SCRIPT_HREF, withVideoScript } from '../shared/videoScript.js';
import { exerciseScriptItem, EXERCISE_SCRIPT_HREF, withExerciseScript } from '../shared/exerciseScript.js';
import { bookStylesheet, stylesheetOverrides, withPalette } from './css.js';
import { xmlAttr, xmlText } from './inline.js';
import type { FileModel, HeadingEntry } from './model.js';
import { docLanguage, walkBook } from './walk.js';
import { writeContentDocument } from './xhtml.js';
import { relativeHref } from './href.js';
import { isRtlLanguage, listNavType, navStrings } from '../package/strings.js';
import { LATIN_BACK_LABELS, latinKeyOf } from '../package/latinStrings.js';
import { INDIC_BACK_LABELS } from '../package/indicStrings.js';
import { SEA_BACK_LABELS } from '../package/seaStrings.js';
import { isJapaneseLanguage } from 'postext';
import { epubMathsWritten, startEpubMaths } from './mathAccess.js';

export const STYLESHEET_HREF = 'styles/book.css';
const TEXT_DIR = 'text/';

/** The accessible name of a footnote's link back to its marker. */
const BACK_LABELS: Record<string, string> = {
  en: 'Back to text',
  es: 'Volver al texto',
  ca: 'Torna al text',
  fr: 'Retour au texte',
  de: 'Zurück zum Text',
  it: 'Torna al testo',
  el: 'Επιστροφή στο κείμενο',
  ru: 'Вернуться к тексту',
  uk: 'Повернутися до тексту',
  be: 'Вярнуцца да тэксту',
  bg: 'Обратно към текста',
  sr: 'Назад на текст',
  mk: 'Назад кон текстот',
  kk: 'Мәтінге оралу',
  ky: 'Текстке кайтуу',
  tt: 'Текстка кайту',
  ba: 'Текстҡа ҡайтыу',
  tg: 'Бозгашт ба матн',
  mn: 'Эх рүү буцах',
  pt: 'Voltar ao texto',
  zh: '返回正文',
  ja: '本文に戻る',
  ko: '본문으로 돌아가기',
  ar: 'العودة إلى النص',
  ...LATIN_BACK_LABELS,
  ...INDIC_BACK_LABELS,
  ...SEA_BACK_LABELS,
};

const SUMMARIES: Record<string, string> = {
  en: 'Reflowable text with structured headings, a navigable table of contents, page numbers of the printed edition, text alternatives for pictures and formulas, and footnotes linked both ways.',
};

function backLabel(lang: string): string {
  return BACK_LABELS[latinKeyOf(lang)] ?? BACK_LABELS[lang.toLowerCase().split('-')[0]!] ?? BACK_LABELS.en!;
}

/** Hrefs and manifest ids of the content documents: `chapter-001.xhtml`
 *  for a chapter's first document, `chapter-001-2.xhtml` for the next
 *  ones of the same chapter (after a part), `part-001.xhtml` for parts. */
function nameFiles(files: FileModel[]): void {
  let parts = 0;
  const perDoc = new Map<number, number>();
  for (const file of files) {
    let name: string;
    if (file.kind === 'part') {
      name = `part-${String(++parts).padStart(3, '0')}`;
    } else {
      const n = (perDoc.get(file.doc) ?? 0) + 1;
      perDoc.set(file.doc, n);
      name = `chapter-${String(file.doc + 1).padStart(3, '0')}${n > 1 ? `-${n}` : ''}`;
    }
    file.href = `${TEXT_DIR}${name}.xhtml`;
    file.itemId = name;
  }
}

/** The navigation tree: headings nested by level (parts at the top). */
function navTree(headings: readonly HeadingEntry[]): EpubNavPoint[] {
  const root: EpubNavPoint[] = [];
  const stack: { level: number; children: EpubNavPoint[] }[] = [{ level: -1, children: root }];
  for (const h of headings) {
    if (!h.listed || !h.label) continue;
    while (stack.length > 1 && stack[stack.length - 1]!.level >= h.level) stack.pop();
    const point: EpubNavPoint = { label: h.label, href: `${h.file.href}#${h.id}` };
    stack[stack.length - 1]!.children.push(point);
    point.children = [];
    stack.push({ level: h.level, children: point.children });
  }
  const prune = (points: EpubNavPoint[]): EpubNavPoint[] =>
    points.map((p) => (p.children && p.children.length > 0 ? { ...p, children: prune(p.children) } : { label: p.label, href: p.href }));
  return prune(root);
}

function coverDocument(imageHref: string, alt: string, title: string, lang: string, dir?: 'rtl'): string {
  const l = xmlAttr(lang);
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" class="pt-cover" lang="${l}" xml:lang="${l}"${dir ? ` dir="${dir}"` : ''}>
<head>
<meta charset="UTF-8"/>
<title>${xmlText(title)}</title>
<link rel="stylesheet" type="text/css" href="${relativeHref(`${TEXT_DIR}cover.xhtml`, STYLESHEET_HREF)}"/>
</head>
<body class="pt-cover">
<section epub:type="cover">
<img role="doc-cover" src="${xmlAttr(relativeHref(`${TEXT_DIR}cover.xhtml`, imageHref))}" alt="${xmlAttr(alt)}"/>
</section>
</body>
</html>
`;
}

const COVER_EXT: Record<string, string> = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp', 'image/svg+xml': 'svg' };

/** Build the publication of a reflowable EPUB: semantic XHTML styled from the
 *  same configuration. */
export async function buildReflowablePublication(docs: EpubSource, options: RenderToEpubOptions): Promise<EpubPublication> {
  const first = docs[0];
  if (!first) throw new Error('buildReflowablePublication: no documents');
  const { signal, onProgress } = options;
  const warn = (w: EpubWarning) => options.onWarning?.(w);
  if (docs.some((d) => d.exercises?.some((r) => r.overlay !== undefined))) {
    warn({ kind: 'unsupported', detail: 'Overlay exercises on composed pages are only interactive in HTML and fixed-layout EPUB' });
  }
  const metaTitle = typeof first.metadata.title === 'string' ? first.metadata.title : '';
  const metadata = {
    ...options.metadata,
    title: options.metadata.title || metaTitle || 'Untitled',
    language: options.metadata.language || docLanguage(first.config, 'en'),
  };

  // The book, in reading order; its formulas as math.output.epub says (#1959).
  await startEpubMaths(first, metadata.language);
  const book = walkBook(docs, { language: metadata.language });
  nameFiles(book.files);
  signal?.throwIfAborted();

  // Pictures and fonts. Only the pictures the text places are written
  // (running heads and opener designs are print furniture here).
  onProgress?.({ phase: 'resources', done: 0, total: 2 });
  const missing: EpubWarning[] = [];
  const images = await imageAssets(docs, options.resourceBytes, (w) => missing.push(w), options, book.tints);
  const videos = await videoAssets(docs, options.resourceBytes);
  for (const w of missing) {
    const fileId = 'fileId' in w ? w.fileId : undefined;
    if (fileId === undefined || book.images.has(fileId) || book.tints?.has(fileId)) warn(w);
  }
  const usedImages = new Set([
    ...[...book.images].map((id) => images.hrefOf(id)),
    ...[...(book.tints ?? [])].flatMap(([id, hexes]) => [...hexes].map((hex) => images.hrefOf(id, hex))),
  ].filter((h): h is string => h !== undefined));
  const fonts = fontAssets(options.fonts ?? []);
  onProgress?.({ phase: 'resources', done: 1, total: 2 });
  signal?.throwIfAborted();

  const vertical = first.config.layout.writingMode === 'vertical-rl';
  const sheetOptions = { vertical, ...(options.linkOutput ? { linkOutput: options.linkOutput } : {}), ...(book.verse ? { verse: true } : {}), ...(book.stanzas ? { stanzas: true } : {}), ...(book.lineNumbers ? { lineNumbers: true } : {}), ...(book.tabs ? { tabs: true } : {}), ...(book.code ? { code: true } : {}), ...(book.wraps ? { wraps: true } : {}), ...(book.labelLayers ? { labelLayers: true } : {}), ...(book.dropCaps?.size ? { dropCaps: [...book.dropCaps] } : {}), ...(book.dots.size > 0 ? { dots: [...book.dots] } : {}), ...(book.clampedHeadings?.size ? { clampedHeadings: [...book.clampedHeadings] } : {}), ...(book.calloutParaStyles?.size ? { calloutParaStyles: [...book.calloutParaStyles] } : {}), ...(book.spaceTiers?.size ? { spaceTiers: [...book.spaceTiers].sort((a, b) => a - b) } : {}), ...(book.pageBreaks ? { pageBreaks: true } : {}), ...(book.turned ? { turned: true } : {}), ...(book.composed ? { composed: { frameStyles: [...(book.frameStyles ?? [])] } } : {}) };
  const sheet = bookStylesheet(first.config, fonts.css, sheetOptions);
  const items: EpubItem[] = [{ id: 'css', href: STYLESHEET_HREF, mediaType: 'text/css', data: sheet.css }];
  // The stylesheet follows the first chapter's configuration. A document
  // whose chapter is configured otherwise (its heading styles, say), or
  // whose part recolours the palette, links a second stylesheet with what
  // changes, shared by the documents that change the same.
  const families = new Set(sheet.families);
  const overrides = new Map<string, string | undefined>();
  const sheets = new Map<string, string>();
  for (const file of book.files) {
    const config = docs[file.doc]!.config;
    if (config === first.config && !file.palette) continue;
    const key = `${file.doc}\u0000${JSON.stringify(file.palette ?? {})}`;
    if (!overrides.has(key)) {
      const own = bookStylesheet(withPalette(config, file.palette), '', sheetOptions);
      for (const family of own.families) families.add(family);
      const css = stylesheetOverrides(sheet.rules, own.rules);
      let href: string | undefined;
      if (css) {
        href = sheets.get(css);
        if (!href) {
          href = `${STYLESHEET_HREF.replace(/\.css$/, '')}-${sheets.size + 2}.css`;
          sheets.set(css, href);
          items.push({ id: `css-${sheets.size + 1}`, href, mediaType: 'text/css', data: `@charset "UTF-8";\n${css}` });
        }
      }
      overrides.set(key, href);
    }
    const href = overrides.get(key);
    if (href) file.stylesheets = [href];
  }
  for (const family of families) {
    if (!fonts.families.has(family)) warn({ kind: 'missingFont', family });
  }
  onProgress?.({ phase: 'resources', done: 2, total: 2 });

  items.push(...fonts.items);
  items.push(...images.items.filter((i) => usedImages.has(i.href)));
  items.push(...videos.items, ...remoteVideoItems(docs, videos));
  const spine: EpubSpineEntry[] = [];
  const landmarks: EpubLandmark[] = [];
  // Landmark names: in the book's language for a right-to-left book,
  // whose navigation document is set right to left in that language
  // (#402), and for a Japanese one (#428), whose reading systems show
  // them in a Japanese interface; in English otherwise, as they have
  // always been written.
  const named = isRtlLanguage(metadata.language) || isJapaneseLanguage(metadata.language) ? navStrings(metadata.language) : undefined;
  const names = {
    cover: named?.cover ?? 'Cover',
    toc: named?.contents ?? 'Table of contents',
    bodymatter: named?.bodymatter ?? 'Start of content',
    bibliography: named?.bibliography ?? 'Bibliography',
    index: named?.index ?? 'Index',
    loi: named?.loi ?? 'List of illustrations',
    lot: named?.lot ?? 'List of tables',
    lov: named?.lov ?? 'List of videos',
  };

  // Cover.
  if (options.cover) {
    const ext = COVER_EXT[options.cover.mediaType] ?? 'img';
    const href = `images/cover.${ext}`;
    items.push({ id: 'cover-image', href, mediaType: options.cover.mediaType, data: options.cover.bytes, properties: ['cover-image'] });
    const lang = book.files[0]?.lang ?? metadata.language;
    items.push({
      id: 'cover',
      href: `${TEXT_DIR}cover.xhtml`,
      mediaType: 'application/xhtml+xml',
      data: coverDocument(href, options.cover.alt ?? metadata.title, metadata.title, lang, book.files[0]?.dir),
    });
    spine.push({ idref: 'cover' });
    landmarks.push({ type: 'cover', label: names.cover, href: `${TEXT_DIR}cover.xhtml` });
  }

  // Content documents.
  const ctx = {
    book,
    bookTitle: metadata.title,
    imageHref: (fileId: string, tint?: string) => images.hrefOf(fileId, tint),
    videoHref: (fileId: string) => videos.hrefOf(fileId),
    stylesheet: STYLESHEET_HREF,
    backLabel,
    exerciseKey: `pt-ex:${metadata.identifier ?? `${metadata.title}:${metadata.language}`}`,
  };
  let maths = book.maths;
  let scripted = false;
  let exercisesScripted = false;
  book.files.forEach((file, i) => {
    signal?.throwIfAborted();
    // A chapter with videos to coordinate links the playback script (#507);
    // one with exercises, the exercise script (#1231).
    const videoSrc = relativeHref(file.href, VIDEO_SCRIPT_HREF);
    const exerciseSrc = relativeHref(file.href, EXERCISE_SCRIPT_HREF);
    const xhtml = withExerciseScript(withVideoScript(writeContentDocument(file, ctx), videoSrc), exerciseSrc);
    if (xhtml.includes('role="math"') || xhtml.includes('<math ')) maths = true;
    if (xhtml.includes(`src="${videoSrc}"`)) scripted = true;
    if (xhtml.includes(`src="${exerciseSrc}"`)) exercisesScripted = true;
    items.push({ id: file.itemId, href: file.href, mediaType: 'application/xhtml+xml', data: xhtml });
    spine.push({ idref: file.itemId, doc: file.doc });
    onProgress?.({ phase: 'documents', done: i + 1, total: book.files.length });
  });
  if (scripted) items.push(videoScriptItem());
  if (exercisesScripted) items.push(exerciseScriptItem());

  // Navigation.
  const toc = navTree(book.headings);
  const pageList = [...book.pages.entries()]
    .filter(([, p]) => p.loc.id)
    .sort(([a], [b]) => a - b)
    .map(([, p]) => ({ label: p.label, href: `${p.loc.file.href}#${p.loc.id}` }));
  const at = (loc: { file: FileModel; id: string }) => `${loc.file.href}#${loc.id}`;
  // The navigation document is no spine item: the landmark names the
  // contents the book prints, when it prints them.
  if (book.contents) landmarks.push({ type: 'toc', label: names.toc, href: at(book.contents) });
  // The lists of figures, tables and videos the book prints (#1949): a
  // landmark each, and a list in the navigation document whose entries
  // lead to the figures.
  const lists: EpubNavList[] = [];
  for (const list of book.lists) {
    const kind = listNavType(list.type);
    if (!kind || lists.some((l) => l.type === kind)) continue;
    landmarks.push({ type: kind, label: names[kind], href: at(list.loc) });
    const items = list.rows.flatMap((row) => {
      const loc = row.resource !== undefined ? book.resources.get(row.resource) : undefined;
      if (!loc) return [];
      const label = [row.number, row.title.trim()].filter((t) => t && t.length > 0).join(' ');
      return [{ label: label || row.resource!, href: at(loc) }];
    });
    lists.push({ type: kind, label: names[kind], items });
  }
  const body = book.files.find((f) => f.kind === 'chapter') ?? book.files[0];
  if (body) landmarks.push({ type: 'bodymatter', label: names.bodymatter, href: body.href });
  if (book.bibliography) landmarks.push({ type: 'bibliography', label: names.bibliography, href: at(book.bibliography) });
  if (book.index) landmarks.push({ type: 'index', label: names.index, href: at(book.index) });

  const features = ['structuralNavigation', 'tableOfContents', 'readingOrder', 'displayTransformability'];
  if (book.altText || options.cover) features.push('alternativeText');
  const written = epubMathsWritten();
  if (maths && written.mathml) features.push('MathML', 'latex');
  if (maths && (written.speech || !written.mathml)) features.push('describedMath');
  if (pageList.length > 0) features.push('pageNavigation', 'printPageNumbers');
  if (book.index) features.push('index');
  features.push('ARIA');
  const visual = usedImages.size > 0 || options.cover !== undefined;
  const accessibility: EpubAccessibility = {
    accessModes: visual ? ['textual', 'visual'] : ['textual'],
    accessModesSufficient: visual && book.missingAlt ? ['textual,visual', 'textual'] : ['textual'],
    features,
    hazards: ['none'],
    summary: SUMMARIES.en!,
  };

  return {
    layout: 'reflowable',
    metadata,
    items,
    spine,
    toc,
    pageList,
    landmarks,
    ...(lists.length > 0 ? { lists } : {}),
    pageProgression: pageProgressionOf(docs),
    ...(vertical ? { writingMode: 'vertical-rl' as const } : {}),
    accessibility,
  };
}

