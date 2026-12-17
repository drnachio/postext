// The laid-out pages as HTML: positioned text the browser can select,
// search and read aloud, written by `renderHtmlBook` (shared with the
// Sandbox's Download as HTML, #1544). One self-contained file (pictures
// and fonts as data URIs) or a folder (index.html beside assets/): the
// files and where they go are this module's. With `--switcher` (#1986)
// the page carries every version, each laid out on its own, the fonts and
// pictures once (`renderHtmlBookVersions`).

import { join } from 'node:path';
import { exerciseAnswerKey, htmlBookFiles, redistributableFaces, renderHtmlBook, renderHtmlBookVersions } from 'postext';
import { diagramInkHex, mimeForFile } from 'postext/bundle';
import { UsageError, type Options } from '../args';
import { measuredWeight, type FontSet } from '../fonts';
import type { Book } from '../input';
import { byteLength, writeOut } from '../io';
import type { Layout } from '../layout';
import type { Reporter, Warning } from '../log';

const dataUri = (mime: string, bytes: Uint8Array | string) =>
  `data:${mime};base64,${Buffer.from(typeof bytes === 'string' ? new TextEncoder().encode(bytes) : bytes).toString('base64')}`;
const safeName = (s: string) => s.replace(/[^\w.-]+/g, '_');

/** One version of a page that carries several. */
export interface HtmlVersionLayout {
  name: string;
  label: string;
  book: Book;
  layout: Layout;
}

export async function writeHtml(
  book: Book, layout: Layout, fonts: FontSet, opts: Options, reporter: Reporter, out: string,
  several?: { versions: readonly HtmlVersionLayout[]; initial?: string },
): Promise<void> {
  const mode = opts.choice('mode', ['single', 'multi'] as const) ?? 'multi';
  const singleFile = out === '-' || /\.html?$/i.test(out);
  const assets = opts.choice('assets', ['embed', 'folder'] as const) ?? (singleFile ? 'embed' : 'folder');
  if (assets === 'folder' && out === '-') throw new UsageError('--assets folder needs an output folder, not stdout');
  const dir = singleFile ? out.replace(/[^/\\]*$/, '') || '.' : out;
  const page = singleFile ? out : join(out, 'index.html');
  const written: Promise<void>[] = [];
  const asset = (path: string, mime: string, bytes: Uint8Array | string): string => {
    if (assets === 'embed') return dataUri(mime, bytes);
    written.push(writeOut(join(dir, 'assets', path), bytes));
    return `assets/${path}`;
  };

  // Pictures (SVGs recoloured for single ink, as the Sandbox shows them);
  // self-hosted videos go beside the page, embedded they show their poster.
  const urls = new Map<string, string>();
  const videoUrls = new Map<string, string>();
  for (const file of htmlBookFiles(book.resources, (id) => book.files.get(id), { inkHex: diagramInkHex(book.config), videos: assets === 'folder' })) {
    (file.kind === 'video' ? videoUrls : urls).set(file.fileId, asset(safeName(file.fileId), mimeForFile(file.fileId), file.content));
  }

  // Fonts: a family the book may not hand on stays out, and the open
  // family it names as its fallback goes in under its name (#993).
  const { faces, notes } = await redistributableFaces(fonts.usedFaces(), book.config.customFonts, (family) => fonts.exportStandIn(family));
  const pageFaces = faces.map((f) => {
    const weight = measuredWeight(f);
    const file = `fonts/${safeName(`${f.family}-${weight}${f.style === 'italic' ? 'i' : ''}.${f.format}`)}`;
    return { family: f.family, weight, style: f.style, url: asset(file, f.format === 'otf' ? 'font/otf' : 'font/ttf', f.bytes) };
  });

  const options = {
    title: book.name,
    lang: book.config.locale ?? book.locale,
    mode,
    faces: pageFaces,
    fontNotes: notes,
    pictureUrl: (fileId: string) => urls.get(fileId),
    videoUrl: (fileId: string) => videoUrls.get(fileId),
    videoPosters: assets === 'embed',
    onWarning: (w: Warning) => reporter.warn(w),
  };
  const html = reporter.time('html', () => several
    ? renderHtmlBookVersions(several.versions.map((v) => ({ name: v.name, label: v.label, docs: v.layout.docs })), { ...options, ...(several.initial ? { initial: several.initial } : {}) })
    : renderHtmlBook(layout.docs, options));
  await Promise.all(written);
  await writeOut(page, html);
  reporter.output({ kind: 'html', path: page, bytes: byteLength(html), pages: layout.pageCount });
  const keyPath = opts.string('answer-key');
  if (keyPath) {
    const keyJson = JSON.stringify(exerciseAnswerKey(layout.docs), null, 2) + '\n';
    await writeOut(keyPath, keyJson);
    reporter.output({ kind: 'answer-key', path: keyPath, bytes: byteLength(keyJson) });
  }
}
