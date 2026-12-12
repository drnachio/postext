// JATS XML (`postext/jats`, #1964): the book as one journal article, its
// figures beside it or packed for PubMed Central or as a MECA package,
// and the Crossref deposit of its DOI; the book as BITS XML (#2005).

import { dirname, extname, basename, join } from 'node:path';
import { createCanvas, loadImage } from '@napi-rs/canvas';
import { setCitationEngineLoader } from 'postext';
import {
  bitsDocument,
  crossrefDeposit,
  jatsDocument,
  jatsPackage,
  type BitsSettings,
  type BitsVersion,
  type JatsFigureFormat,
  type JatsMathMode,
  type JatsPackageKind,
  type JatsProfile,
  type JatsRaster,
  type JatsReferenceMode,
  type JatsResult,
  type JatsSettings,
  type JatsTagSet,
  type JatsVersion,
} from 'postext/jats';
import { UsageError, type Options } from '../args';
import type { Book, BookChapter } from '../input';
import { byteLength, writeOut } from '../io';
import type { Reporter } from '../log';
import { loadSvgImage, drawsSvgAtSize } from '../svgImage';
import { resourceBytes } from './docx';

// The reference list and the citations as the book's citation style
// formats them.
setCitationEngineLoader(() => import('postext-citeproc/register'));

export const JATS_TAG_SETS = ['publishing', 'archiving', 'authoring'] as const satisfies readonly JatsTagSet[];
export const JATS_VERSIONS = ['1.4', '1.3'] as const satisfies readonly JatsVersion[];
export const JATS_PROFILES = ['none', 'pmc', 'scielo'] as const satisfies readonly JatsProfile[];
export const JATS_MATH = ['mathml+tex', 'mathml', 'tex'] as const satisfies readonly JatsMathMode[];
export const JATS_REFERENCES = ['both', 'element', 'mixed'] as const satisfies readonly JatsReferenceMode[];
export const JATS_FIGURES = ['original', 'png', 'tiff'] as const satisfies readonly JatsFigureFormat[];
export const JATS_PACKAGES = ['zip', 'pmc', 'meca'] as const satisfies readonly JatsPackageKind[];
export const BITS_VERSIONS = ['2.2', '2.1'] as const satisfies readonly BitsVersion[];
export const BITS_PACKAGES = ['zip'] as const;

/** The writer's settings from the options; `prefix` is `jats-` in `postext
 *  build`, where `--profile` and `--math` mean other things. */
export function jatsSettings(opts: Options, prefix = ''): JatsSettings {
  const s: JatsSettings = {};
  const tagSet = opts.choice(`${prefix}tag-set`, JATS_TAG_SETS);
  if (tagSet) s.tagSet = tagSet;
  const version = opts.choice(prefix ? `${prefix}version` : 'jats-version', JATS_VERSIONS);
  if (version) s.version = version;
  const profile = opts.choice(`${prefix}profile`, JATS_PROFILES);
  if (profile) s.profile = profile;
  const math = opts.choice(`${prefix}math`, JATS_MATH);
  if (math) s.math = math;
  const references = opts.choice(`${prefix}references`, JATS_REFERENCES);
  if (references) s.references = references;
  // PMC takes TIFF or PNG figures, not SVG.
  const figures = opts.choice(`${prefix}figures`, JATS_FIGURES) ?? (profile === 'pmc' ? 'png' : undefined);
  if (figures) s.figureFormat = figures;
  return s;
}

/** A picture's pixels, for a figure written as PNG or TIFF. */
async function rasterize(bytes: Uint8Array, format: string, width?: number, height?: number): Promise<JatsRaster | undefined> {
  const svg = format === 'svg' || format === 'svg+xml';
  const image = svg ? await loadSvgImage(new TextDecoder().decode(bytes)) : await loadImage(Buffer.from(bytes));
  // An SVG at 300 dpi over its CSS pixels, as print figures are asked for.
  const scale = svg ? 300 / 96 : 1;
  const w = Math.max(1, Math.round((width ?? image.width) * scale));
  const h = Math.max(1, Math.round((height ?? image.height) * scale));
  const canvas = svg ? drawsSvgAtSize(createCanvas(w, h)) : createCanvas(w, h);
  const g = canvas.getContext('2d');
  g.drawImage(image, 0, 0, w, h);
  const data = g.getImageData(0, 0, w, h).data;
  return { width: w, height: h, rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength) };
}

export interface JatsJob {
  chapters: readonly BookChapter[];
  settings: JatsSettings;
  package?: JatsPackageKind;
  /** The typeset article, packed beside the XML. */
  pdf?: Uint8Array;
  crossref?: { out: string; depositorName: string; depositorEmail: string; registrant: string; resourceUrl?: string };
}

export async function writeJats(book: Book, job: JatsJob, reporter: Reporter, out: string): Promise<JatsResult> {
  const result = await reporter.time('jats', () => jatsDocument({
    chapters: job.chapters.map((c, i) => ({ id: c.file ?? `chapter-${i + 1}`, markdown: c.markdown })),
    config: book.config,
    resources: book.resources,
    resourceBytes: resourceBytes(book),
    rasterize: (bytes, format, w, h) => rasterize(bytes, format, w, h).catch(() => undefined),
    jats: job.settings,
  }));
  for (const w of result.warnings) {
    reporter.warn({ kind: `jats.${w.code}`, severity: w.code === 'xmlInvalid' ? 'error' : 'warning', message: w.message, ...(w.path ? { at: w.path } : {}) });
  }
  const name = basename(out, extname(out)) || 'article';
  if (job.package) {
    const bytes = jatsPackage(result, { kind: job.package, name, ...(job.pdf ? { pdf: job.pdf } : {}) });
    await writeOut(out, bytes);
    reporter.output({ kind: `jats-${job.package}`, path: out, bytes: byteLength(bytes) });
  } else {
    await writeOut(out, result.xml);
    reporter.output({ kind: 'jats', path: out, bytes: byteLength(result.xml) });
    // The figures beside the XML, at the paths its `xlink:href`s name.
    const dir = out === '-' ? '.' : dirname(out);
    for (const a of result.assets) await writeOut(join(dir, a.path), a.bytes);
    if (job.pdf && out !== '-') {
      const pdfPath = join(dir, `${name}.pdf`);
      await writeOut(pdfPath, job.pdf);
      reporter.output({ kind: 'pdf', path: pdfPath, bytes: byteLength(job.pdf) });
    }
  }
  if (job.crossref) {
    const c = job.crossref;
    const doi = result.article.doi;
    if (!doi) throw new UsageError('--crossref needs the article\'s DOI (article.doi in the front matter)');
    const xml = crossrefDeposit(result.article, {
      depositor: { name: c.depositorName, email: c.depositorEmail },
      registrant: c.registrant,
      resourceUrl: c.resourceUrl ?? `https://doi.org/${doi}`,
      references: result.references,
      abstract: result.abstract,
    });
    await writeOut(c.out, xml);
    reporter.output({ kind: 'crossref', path: c.out, bytes: byteLength(xml) });
  }
  return result;
}

/** The Crossref options (`--crossref` and the depositor's), checked. */
export function crossrefJob(opts: Options, prefix = ''): JatsJob['crossref'] {
  const out = opts.string(`${prefix}crossref`);
  if (!out) return undefined;
  const depositorName = opts.string(`${prefix}depositor-name`);
  const depositorEmail = opts.string(`${prefix}depositor-email`);
  const registrant = opts.string(`${prefix}registrant`);
  if (!depositorName || !depositorEmail || !registrant) {
    throw new UsageError(`--${prefix}crossref needs --${prefix}depositor-name, --${prefix}depositor-email and --${prefix}registrant`);
  }
  const resourceUrl = opts.string(`${prefix}resource-url`);
  return { out, depositorName, depositorEmail, registrant, ...(resourceUrl ? { resourceUrl } : {}) };
}

/** The BITS writer's settings from the options; `prefix` is `bits-` in
 *  `postext build`. */
export function bitsSettings(opts: Options, prefix = ''): BitsSettings {
  const s: BitsSettings = {};
  const version = opts.choice('bits-version', BITS_VERSIONS);
  if (version) s.version = version;
  const math = opts.choice(`${prefix}math`, JATS_MATH);
  if (math) s.math = math;
  const references = opts.choice(`${prefix}references`, JATS_REFERENCES);
  if (references) s.references = references;
  const figures = opts.choice(`${prefix}figures`, JATS_FIGURES);
  if (figures) s.figureFormat = figures;
  return s;
}

export interface BitsJob {
  chapters: readonly BookChapter[];
  settings: BitsSettings;
  /** Pack the XML, its figures and the PDF into a zip. */
  package?: boolean;
  pdf?: Uint8Array;
}

/** The book as BITS XML, its figures beside it or packed with it. */
export async function writeBits(book: Book, job: BitsJob, reporter: Reporter, out: string): Promise<void> {
  const result = await reporter.time('bits', () => bitsDocument({
    chapters: job.chapters.map((c, i) => ({ id: c.file ?? `chapter-${i + 1}`, markdown: c.markdown })),
    config: book.config,
    resources: book.resources,
    resourceBytes: resourceBytes(book),
    rasterize: (bytes, format, w, h) => rasterize(bytes, format, w, h).catch(() => undefined),
    bits: job.settings,
    ...(book.manifest?.name ? { title: book.manifest.name } : {}),
  }));
  for (const w of result.warnings) {
    reporter.warn({ kind: `bits.${w.code}`, severity: w.code === 'xmlInvalid' ? 'error' : 'warning', message: w.message, ...(w.path ? { at: w.path } : {}) });
  }
  const name = basename(out, extname(out)) || 'book';
  if (job.package) {
    const bytes = jatsPackage(result, { kind: 'zip', name, ...(job.pdf ? { pdf: job.pdf } : {}) });
    await writeOut(out, bytes);
    reporter.output({ kind: 'bits-zip', path: out, bytes: byteLength(bytes) });
    return;
  }
  await writeOut(out, result.xml);
  reporter.output({ kind: 'bits', path: out, bytes: byteLength(result.xml) });
  const dir = out === '-' ? '.' : dirname(out);
  for (const a of result.assets) await writeOut(join(dir, a.path), a.bytes);
  if (job.pdf && out !== '-') {
    const pdfPath = join(dir, `${name}.pdf`);
    await writeOut(pdfPath, job.pdf);
    reporter.output({ kind: 'pdf', path: pdfPath, bytes: byteLength(job.pdf) });
  }
}
