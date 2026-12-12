/**
 * Where the reader is, in the URL fragment — a permalink:
 *
 *     #preset=P&lang=L&view=V&chapter=C&page=N
 *     #project=ID&view=V&chapter=C&page=N
 *     #project=ID&lang=L&view=V&chapter=C&page=N   (a project in several languages)
 *
 * The book on screen is a preset (its manifest id, plus the content locale
 * a bilingual bundle was opened in) or a local project (its storage id —
 * only the browser holding the project can follow such a link); `view` is
 * the viewer tab (canvas, pdf, folio, html, epub, scorm or jats); the chapter is
 * 1-based and the page the number printed on it (the book's page number,
 * as the chapter is laid out continuing the chapters before it). A reload
 * — or a shared link — thus lands on the same page of the same chapter of
 * the same book in the same viewer. The provider opens the book the
 * fragment names, the canvas and HTML viewers write the page as the reader
 * scrolls and jump to it once their document is ready, and the PDF viewer
 * opens its iframe at that page; the EPUB tab, which always takes the
 * whole book, has no page of its own. A part the fragment leaves out means
 * "whatever is there": no book keeps the one last open, no page lands on
 * the chapter's first page.
 */

import { canonicalLocaleTag } from 'postext';
import type { ViewportTab } from '../types/props.js';
import { hasWindow } from '../env/window.js';

export interface ViewHash {
  /** Manifest id of the preset on screen, or null when absent / in project
   *  mode. */
  preset: string | null;
  /** Storage id of the local project on screen, or null. */
  project: string | null;
  /** Content locale the preset was opened in (`es`, `en`, `zh-Hant`…),
   *  as a canonical BCP 47 tag (`zh-hant` reads `zh-Hant`), or null. A
   *  project names it only when it keeps several editions (#903). */
  lang: string | null;
  /** Viewer tab, or null. */
  view: ViewportTab | null;
  /** 0-based chapter index, or null when absent/invalid. */
  chapter: number | null;
  /** Book page number (`VDTPage.pageNumberValue`), or null when absent /
   *  invalid. Never an index: the same page keeps its number whichever
   *  chapter's document it is read from. */
  page: number | null;
}

export const EMPTY_VIEW_HASH: ViewHash = { preset: null, project: null, lang: null, view: null, chapter: null, page: null };

/** The viewers, in the order of the tab bar (the guide names them so). */
export const VIEWPORT_TABS: readonly ViewportTab[] = ['canvas', 'pdf', 'folio', 'html', 'epub', 'scorm', 'jats'];

/** Whether a stored or linked value names one of the viewers. */
export function isViewportTab(value: unknown): value is ViewportTab {
  return VIEWPORT_TABS.includes(value as ViewportTab);
}
/** A BCP 47-ish tag: `es`, `en-US`, `pt-BR`, `zh-Hant`. */
const LANG_RE = /^[a-zA-Z]{2,3}(?:-[a-zA-Z0-9]{1,8})*$/;

/** A `lang=` value as a canonical tag (`zh-hant` → `zh-Hant`, `PT-br` →
 *  `pt-BR`); null when it is not a well-formed tag. */
function readLang(hash: string): string | null {
  const raw = readParam(hash, 'lang');
  return raw !== null && LANG_RE.test(raw) ? canonicalLocaleTag(raw) ?? null : null;
}

/** Two `lang` parts naming the same tag, case aside (null only matches
 *  null). */
function sameLang(a: string | null, b: string | null): boolean {
  return a === b || (a !== null && b !== null && a.toLowerCase() === b.toLowerCase());
}
/** Ids are what a manifest or the id generator produced: no separators of
 *  the fragment's own syntax, nothing unreasonably long. */
const ID_RE = /^[^&#=\s]{1,128}$/;

function readParam(hash: string, key: string): string | null {
  const m = new RegExp(`(?:^|[#&])${key}=([^&]*)(?:&|$)`).exec(hash);
  if (!m) return null;
  try {
    return decodeURIComponent(m[1]!);
  } catch {
    return null;
  }
}

function readNumber(hash: string, key: string): number | null {
  const raw = readParam(hash, key);
  if (raw === null || !/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return Number.isFinite(n) && n >= 1 ? n : null;
}

function readId(hash: string, key: string): string | null {
  const raw = readParam(hash, key);
  return raw !== null && ID_RE.test(raw) ? raw : null;
}

/** The view a fragment names (see the module comment); unknown or
 *  malformed parts read as null. A fragment naming both a preset and a
 *  project keeps the project (the more specific of the two). */
export function parseViewHash(hash: string): ViewHash {
  const project = readId(hash, 'project');
  const preset = project === null ? readId(hash, 'preset') : null;
  const lang = readLang(hash);
  const view = readParam(hash, 'view');
  const chapter = readNumber(hash, 'chapter');
  return {
    preset,
    project,
    lang,
    view: isViewportTab(view) ? view : null,
    chapter: chapter === null ? null : chapter - 1,
    page: readNumber(hash, 'page'),
  };
}

/** The view carried by the URL hash. */
export function readViewHash(): ViewHash {
  if (!hasWindow()) return EMPTY_VIEW_HASH;
  return parseViewHash(window.location.hash);
}

/** Fragment for a view, every null (or missing) part left out. */
export function viewHashFragment(view: Partial<ViewHash>): string {
  const parts: string[] = [];
  if (view.project != null) {
    parts.push(`project=${encodeURIComponent(view.project)}`);
    // The edition of a project that keeps several languages (#903).
    if (view.lang != null) parts.push(`lang=${encodeURIComponent(view.lang)}`);
  } else if (view.preset != null) {
    parts.push(`preset=${encodeURIComponent(view.preset)}`);
    if (view.lang != null) parts.push(`lang=${encodeURIComponent(view.lang)}`);
  }
  if (view.view != null) parts.push(`view=${view.view}`);
  if (view.chapter != null) parts.push(`chapter=${view.chapter + 1}`);
  if (view.page != null) parts.push(`page=${view.page}`);
  return parts.length ? `#${parts.join('&')}` : '';
}

/** Whether the fragment asks to offer the original when the preset it
 *  names opens on a draft (`restore=ask`, carried by the host's homepage
 *  links). It is never written back: the next write of the fragment drops
 *  it, so a reload does not ask again. */
export function hashAsksRestore(hash: string): boolean {
  return readParam(hash, 'restore') === 'ask';
}

/** Store a view in the hash without adding a history entry. Only the
 *  parts given change: a viewer reporting its page leaves the book alone,
 *  the provider naming the book leaves the page alone. Null drops a part. */
export function writeViewHash(patch: Partial<ViewHash>): void {
  if (!hasWindow()) return;
  const next = viewHashFragment({ ...readViewHash(), ...patch });
  if (window.location.hash === next) return;
  try {
    // An empty fragment still needs a target: `''` would keep the old hash.
    window.history.replaceState(window.history.state, '', next || window.location.pathname + window.location.search);
  } catch {
    // Some embedding contexts forbid history writes; the hash is a nicety.
  }
}

/** The book part of a view: which preset (in which locale) or project. */
export type ViewHashBook = Pick<ViewHash, 'preset' | 'project' | 'lang'>;

/** Whether two views name the same book. A view without a book names
 *  whatever is open; a preset without a locale names it in any locale.
 *  Locale tags compare case aside. */
export function sameBook(wanted: ViewHashBook, actual: ViewHashBook): boolean {
  if (wanted.project !== null) {
    if (wanted.project !== actual.project) return false;
    // A project in one language names none: any edition matches then.
    return wanted.lang === null || actual.lang === null || sameLang(wanted.lang, actual.lang);
  }
  if (wanted.preset !== null) {
    if (actual.project !== null || wanted.preset !== actual.preset) return false;
    return wanted.lang === null || sameLang(wanted.lang, actual.lang);
  }
  return true;
}

/** `#page=N` fragment (1-based) for a PDF viewer URL, or '' when unset. */
export function pdfPageFragment(pageIndex: number | null): string {
  return pageIndex === null ? '' : `#page=${pageIndex + 1}`;
}

/** Keys of the fragment's own syntax: never a host's bundle key. */
const RESERVED_KEYS = new Set(['preset', 'project', 'lang', 'view', 'chapter', 'page', 'restore']);
const BUNDLE_KEY_RE = /^[a-z][a-z0-9-]{0,31}$/;

/** A book a host links to by a key of its own (`#recipe=ID&lang=L`, see
 *  `PostextSandboxProps.hashBundles`). */
export interface HashBundleRef {
  key: string;
  id: string;
  lang: string | null;
}

/** The first of `keys` the fragment carries, with its id and `lang=`;
 *  null when it names none (or a malformed id). Reserved keys and keys
 *  that are not plain lowercase words are ignored. */
export function parseHashBundle(hash: string, keys: readonly string[]): HashBundleRef | null {
  for (const key of keys) {
    if (RESERVED_KEYS.has(key) || !BUNDLE_KEY_RE.test(key)) continue;
    const id = readId(hash, key);
    if (id === null) continue;
    return { key, id, lang: readLang(hash) };
  }
  return null;
}

/** The stable origin a project imported from a hash bundle is recorded
 *  with: the same link finds it again. The locale is lower-cased, as the
 *  links read before tags were canonicalised recorded it. */
export function hashBundleOrigin(ref: HashBundleRef): string {
  return `${ref.key}:${ref.id}:${ref.lang?.toLowerCase() ?? ''}`;
}

/** The link a project imported from a hash bundle was recorded with
 *  (`hashBundleOrigin`), read back; null for any other origin. */
export function parseHashBundleOrigin(origin: string | undefined): HashBundleRef | null {
  if (!origin) return null;
  const m = /^([a-z][a-z0-9-]{0,31}):(.+):([^:]*)$/.exec(origin);
  if (!m || RESERVED_KEYS.has(m[1]!)) return null;
  return { key: m[1]!, id: m[2]!, lang: m[3] ? m[3] : null };
}

/** The fragment of a hash bundle link (`#recipe=ID&lang=L`), with the
 *  view, chapter and page it opens on (#1011). */
export function hashBundleFragment(ref: HashBundleRef, view: Pick<Partial<ViewHash>, 'view' | 'chapter' | 'page'> = {}): string {
  const parts = [`${ref.key}=${encodeURIComponent(ref.id)}`];
  if (ref.lang) parts.push(`lang=${encodeURIComponent(ref.lang)}`);
  const rest = viewHashFragment(view).replace(/^#/, '');
  return `#${parts.join('&')}${rest ? `&${rest}` : ''}`;
}

/** The book last open, as storage remembers it. */
export interface StoredBook {
  projectId: string | null;
  presetId: string | null;
  presetLocale: string | null;
}

/** Whether the page was opened on a link to a book other than the one
 *  storage would show: then the stored book is not rendered at all, the
 *  sandbox boots straight into the linked one. A bundle link always
 *  qualifies (it is imported, or found among the projects, first). */
export function hashNamesOtherBook(view: ViewHashBook, stored: StoredBook, bundle: HashBundleRef | null): boolean {
  if (bundle) return true;
  if (view.project !== null) return view.project !== stored.projectId;
  if (view.preset !== null) {
    if (stored.projectId !== null || view.preset !== stored.presetId) return true;
    return view.lang !== null && !sameLang(view.lang, stored.presetLocale);
  }
  return false;
}
