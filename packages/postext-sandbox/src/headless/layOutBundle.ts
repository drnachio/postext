// A `.postext` bundle laid out as the Sandbox lays it out, without the
// interface (#736): the bundle is opened and read with the functions the
// project import uses, its fonts are loaded and sent to the layout worker
// by the font loader, and every chapter is built through the layout
// service, each continuing the one before as the paginator chains them.
// `pnpm cookbook sandbox` runs it in a page, on the working tree, against
// every recipe bundle: four defects of 1.25 and 1.26 sat between a pen and
// its bundle in the Sandbox with every capture check green.
//
// It composes shared functions and has no logic of its own to drift from
// the provider's: where the provider does more (IndexedDB projects, layout
// records in state, viewers), nothing here stands in for it. Not exported
// from the package index.

import type { PostextConfig, VDTDocument } from 'postext';
import { createLayoutWorker, type LayoutWorkerHandle, type MeasureMode } from 'postext/worker';
import { paginateBook } from '../book/paginate.js';
import { withDefaultResourceTypes } from '../context/defaultConfig.js';
import {
  declareStandIns, ensureConfigFontsLoaded, fontLoaderState, getConfigFontFamilies, loadVerticalTwins, preloadConfigFonts, setCustomFonts,
  unansweredFontRequests,
} from '../controls/fonts/fontLoader.js';
import { withHyphenationLocale } from '../controls/language/hyphenation.js';
import { parseBundle } from '../presets/bundle.js';
import { openBundleZip } from '../presets/zip.js';
import { putFontFile } from '../storage/fontStorage.js';
import { projectFileId, projectFontFileId } from '../storage/projectFiles.js';
import { generateChapterId, generateProjectId } from '../storage/projects.js';
import { engineFallbackOf } from '../worker/engineFallback.js';
import { configureLayoutEngine, settledLayoutEngine, type LayoutEngine } from '../worker/layoutEngine.js';
import { createLayoutService } from '../worker/LayoutService.js';

export interface LayOutBundleOptions {
  /** The interface language the Sandbox would open the bundle in: the
   *  bundle's edition, the resource types and the hyphenation patterns of
   *  a document that names no language follow it. */
  locale: string;
  /** The layout worker (`worker/layout.worker.ts`, built by the host). */
  worker?: Worker;
  /** A worker handle, in place of `worker` (a test's stub). */
  handle?: LayoutWorkerHandle;
  /** What the worker measures text with (#1944): the canvas, the
   *  default, or the font files with HarfBuzz, as the CLI does. */
  measure?: MeasureMode;
  /** Where the worker loads HarfBuzz from with `measure: 'harfbuzz'`. */
  harfbuzzWasm?: string | URL | ArrayBuffer;
  /** The engine (#2805), as the Sandbox's `engine` and `sessionWasmUrl`. */
  engine?: LayoutEngine;
  sessionWasmUrl?: string;
  /** What identifies a chapter's layout, by the host's own measure. */
  layoutHash?: (doc: VDTDocument) => string;
  /** What identifies a chapter's lines whatever their boxes measure: the
   *  host compares it where the faces are another build of the family than
   *  the ones its own hash was taken with (#736). */
  linesHash?: (doc: VDTDocument) => string;
  /** A document's warnings as the host keys them; without it, their kinds. */
  warningsOf?: (doc: VDTDocument) => string[];
}

export interface LaidOutChapter {
  title: string;
  pages: number;
  hash?: string;
  lines?: string;
  warnings: string[];
  /** Why the native engine, when asked for, did not lay it out. */
  engineFallback?: string;
}

/** The faces of one family: those the page's font set holds and those the
 *  worker was sent, each as "400 normal ×3" (files of one weight and
 *  slant, as a family cut by `unicode-range` has them). */
export interface FamilyFaces {
  page: string[];
  worker: string[];
}

export interface LaidOutBundle {
  /** The language the bundle was read in (`LoadedPreset.locale`). */
  locale: string;
  chapters: LaidOutChapter[];
  /** False when the plan did not settle (a chapter kept being asked for). */
  settled: boolean;
  /** Why the whole bundle was laid out by the TypeScript engine although
   *  the native one was asked for (#2805). */
  engineReason?: string;
  /** How many builds the layout service ran. */
  builds: number;
  fonts: Record<string, FamilyFaces>;
  /** The font requests the network did not answer (an error, a request
   *  given up): the layout is then one without those files, not the
   *  book's. */
  unanswered: string[];
}

/** "400 normal ×3", in the order first seen. */
function counted(faces: readonly string[]): string[] {
  const counts = new Map<string, number>();
  for (const face of faces) counts.set(face, (counts.get(face) ?? 0) + 1);
  return [...counts].map(([face, n]) => (n > 1 ? `${face} ×${n}` : face));
}

const unquoted = (family: string) => family.replace(/^['"]|['"]$/g, '');

/** The faces of `families` in the page's font set, with what did not load. */
function pageFaces(families: readonly string[]): Map<string, string[]> {
  const out = new Map<string, string[]>(families.map((f) => [f, []]));
  if (typeof document === 'undefined' || !document.fonts) return out;
  for (const face of document.fonts) {
    const list = out.get(unquoted(face.family));
    if (list) list.push(`${face.weight} ${face.style}${face.status === 'loaded' ? '' : ` (${face.status})`}`);
  }
  return out;
}

/**
 * Open `bytes` as the Sandbox opens a bundle and lay every chapter out
 * through the layout service. The steps, each the provider's own:
 *
 *  1. `openBundleZip` and `parseBundle`, with the ids a project import
 *     gives the files (`context/projectActions.ts` `importBundleBytes`);
 *  2. the bundle's font files stored, then `setCustomFonts` (`applyRecord`);
 *  3. `preloadConfigFonts`, `ensureConfigFontsLoaded`, `loadVerticalTwins`
 *     and `declareStandIns`, the font steps of a preview before its build;
 *  4. the book planned and its pending chapter built (`paginateBook`)
 *     with the configuration `withHyphenationLocale` gives, until none is
 *     pending (`viewport/ChapterPaginator.tsx`).
 *
 * The layout records a bundle ships (`layouts.json`) are not taken: every
 * chapter goes through the worker, which is what there is to check.
 */
/** Where the layout under way stands (#757): the step of this entry, the
 *  loader's requests, the layout service and the worker's messages. A
 *  check that waited in vain asks for it (`pnpm cookbook sandbox`). */
export function layOutState(): unknown {
  return { step: stepNow.step, sinceMs: Date.now() - stepNow.at, loader: fontLoaderState(), service: serviceNow?.state?.() ?? null, worker: { ...workerNow, lastAgoMs: workerNow.lastAt ? Date.now() - workerNow.lastAt : null } };
}

let stepNow = { step: 'not started', at: Date.now() };
let serviceNow: { state?(): unknown } | null = null;
const workerNow = { posted: 0, received: 0, last: '', lastAgoMs: null as number | null, errors: [] as string[], lastAt: 0 };
const step = (name: string): void => { stepNow = { step: name, at: Date.now() }; };

export async function layOutBundle(bytes: Uint8Array, options: LayOutBundleOptions): Promise<LaidOutBundle> {
  const { locale } = options;
  configureLayoutEngine({ engine: options.engine, sessionWasmUrl: options.sessionWasmUrl, measure: options.measure });
  step('opening the bundle');
  // What the worker is told and what it says, counted.
  if (options.worker) {
    const raw = options.worker;
    const post = raw.postMessage.bind(raw) as (message: unknown, transfer?: Transferable[]) => void;
    raw.postMessage = ((message: unknown, transfer?: Transferable[]) => {
      workerNow.posted++;
      return transfer ? post(message, transfer) : post(message);
    }) as Worker['postMessage'];
    raw.addEventListener('message', (event: MessageEvent<{ kind?: string; id?: number }>) => {
      workerNow.received++;
      workerNow.last = `${event.data?.kind ?? '?'} #${event.data?.id ?? '?'}`;
      workerNow.lastAt = Date.now();
    });
    raw.addEventListener('error', (event) => { workerNow.errors.push(String(event.message ?? 'error')); });
    raw.addEventListener('messageerror', () => { workerNow.errors.push('messageerror'); });
  }
  const projectId = generateProjectId();
  const opened = openBundleZip(bytes);
  const manifestId = (opened.manifest as { id?: unknown } | null)?.id;
  const summaryId = typeof manifestId === 'string' ? manifestId : 'bundle';
  const loaded = await parseBundle(opened.manifest, opened.readFile, {
    locale,
    summary: { id: summaryId, name: summaryId, source: 'private', available: true },
    ids: { blob: (file) => projectFileId(projectId, file), font: (file) => projectFontFileId(projectId, file) },
    chapterIds: generateChapterId,
  });
  // The custom faces are read from the font store, by the page and for the worker.
  step('storing the bundle\'s font files');
  await Promise.all(loaded.fonts.map((file) => putFontFile(file)));
  const config: PostextConfig = withDefaultResourceTypes(loaded.config, locale);
  setCustomFonts(config.customFonts, { newBook: true });

  const { chapters, resources } = loaded;
  const texts = chapters.map((c) => c.markdown);
  const effective = withHyphenationLocale(config, locale);
  step('preloadConfigFonts');
  await preloadConfigFonts(config);
  step('ensureConfigFontsLoaded');
  await ensureConfigFontsLoaded(effective, texts);
  step('loadVerticalTwins');
  await loadVerticalTwins(effective, texts);
  step('declareStandIns');
  await declareStandIns(effective, texts);
  step('the layout service');

  // The worker's faces, read before they are handed over (the buffers are
  // transferred).
  const sent = new Map<string, string[]>();
  const inner = options.handle ?? createLayoutWorker({
    ...(options.worker ? { worker: options.worker } : {}),
    ...(options.measure ? { measure: options.measure } : {}),
    ...(options.harfbuzzWasm ? { harfbuzzWasm: options.harfbuzzWasm } : {}),
  });
  const handle: LayoutWorkerHandle = {
    ...inner,
    registerFonts: (faces) => {
      for (const face of faces) {
        const list = sent.get(face.family) ?? [];
        list.push(`${face.weight} ${face.style ?? 'normal'}`);
        sent.set(face.family, list);
      }
      return inner.registerFonts(faces);
    },
    unregisterFonts: (families) => inner.unregisterFonts(families),
    build: (content, cfg, opts) => inner.build(content, cfg, opts),
    warm: (content, cfg, opts) => inner.warm(content, cfg, opts),
    dispose: () => inner.dispose(),
  };
  // Nobody watches a first layout here: the one with every face is waited
  // for, as long as the requests themselves are (#757).
  const service = createLayoutService({ handle, fontCeilingMs: Infinity });
  serviceNow = service;
  let builds = 0;
  let laidOut: Awaited<ReturnType<typeof paginateBook>>;
  try {
    laidOut = await paginateBook({
      chapters, config, effective, resources, ...(loaded.start ? { start: loaded.start } : {}),
      build: (content, cfg, cacheKey) => service.build({ clientId: 'headless', priority: 'background', content, config: cfg, cacheKey }),
      onChapter: (index, count) => step(`build ${++builds}, chapter ${index + 1} of ${count}`),
    });
  } finally {
    service.dispose();
  }
  const { docs } = laidOut;
  builds = laidOut.builds;

  const families = getConfigFontFamilies(effective, texts);
  const onPage = pageFaces(families);
  const fonts: Record<string, FamilyFaces> = {};
  for (const family of families) fonts[family] = { page: counted(onPage.get(family) ?? []), worker: counted(sent.get(family) ?? []) };
  const kinds = (doc: VDTDocument) => [
    ...(doc.contentWarnings ?? []).map((w) => w.kind),
    ...(doc.warnings ?? []).map((w) => w.kind),
    ...(doc.configWarnings ?? []).map((w) => w.kind),
  ];
  const { reason: engineReason } = await settledLayoutEngine();
  return {
    locale: loaded.locale,
    ...(engineReason !== undefined ? { engineReason } : {}),
    settled: laidOut.settled && chapters.every((c) => docs.has(c.id)),
    unanswered: unansweredFontRequests(),
    builds,
    fonts,
    chapters: chapters.filter((c) => docs.has(c.id)).map((c) => {
      const doc = docs.get(c.id)!;
      return {
        title: c.title,
        pages: doc.pages.length,
        ...(options.layoutHash ? { hash: options.layoutHash(doc) } : {}),
        ...(options.linesHash ? { lines: options.linesHash(doc) } : {}),
        warnings: options.warningsOf ? options.warningsOf(doc) : kinds(doc),
        ...(engineFallbackOf(doc) !== undefined ? { engineFallback: engineFallbackOf(doc) } : {}),
      };
    }),
  };
}
