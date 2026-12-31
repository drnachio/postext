// A book of the Books panel written as a JATS journal article (#1964), in
// the compile worker: the XML (zipped with its figures when it has any),
// PubMed Central's package with the book's PDF, a NISO MECA package, or
// the Crossref deposit of its DOI. The XML is written from the chapters'
// Markdown (`postext/jats`): no layout, but for the PMC package's PDF.
// The same book as BITS XML (#2005), the JATS tag suite for books.

import { setCitationEngineLoader, type PostextConfig, type Resource } from 'postext';
import { bitsDocument, crossrefDeposit, jatsDocument, jatsPackage, type JatsResult, type JatsWarning } from 'postext/jats';
import type { SvgRasterizer } from 'postext-pdf';
import type { BookStart } from '../../book/types.js';
import { getBlob } from '../../storage/blobStore.js';
import { JATS_NO_DOI, type BitsCompileOptions, type JatsCompileOptions } from './jatsOptions.js';
import { rasterizeFigure } from './rasterize.js';

// The reference list and the citations as the book's citation style
// formats them.
setCitationEngineLoader(() => import('postext-citeproc/register'));

export interface JatsCompileInput {
  chapters: readonly { id: string; markdown: string }[];
  config: PostextConfig;
  start?: BookStart;
  resources: Resource[];
  /** The edition's language: the article's when neither the article nor
   *  the book names one. */
  locale: string;
  options: JatsCompileOptions;
  /** The file's name, without extension. */
  baseName: string;
  rasterizeSvg: SvgRasterizer;
  /** The book's PDF, for the PMC package. */
  pdf?: () => Promise<Uint8Array>;
  onProgress: (phase: 'inputs' | 'resources' | 'package', done: number, total: number) => void;
}

export interface JatsCompiled {
  bytes: Uint8Array;
  fileName: string;
  mime: string;
  result: JatsResult;
}

/** The bytes of every file the resources name, from the blob store. */
export async function resourceFiles(resources: readonly Resource[]): Promise<Map<string, Uint8Array>> {
  const ids = new Set<string>();
  for (const r of resources) for (const id of [r.bitmap?.fileId, r.bitmap?.printFileId, r.svg?.fileId]) if (id) ids.add(id);
  const out = new Map<string, Uint8Array>();
  await Promise.all([...ids].map(async (id) => {
    const blob = await getBlob(id).catch(() => null);
    if (blob) out.set(id, new Uint8Array(blob.bytes));
  }));
  return out;
}

export async function compileJats(input: JatsCompileInput): Promise<JatsCompiled> {
  const { options } = input;
  const pdf = options.output === 'pmc' && input.pdf ? await input.pdf() : undefined;
  input.onProgress('inputs', 0, 1);
  const files = await resourceFiles(input.resources);
  input.onProgress('resources', 0, 1);
  const config = input.config.locale ? input.config : { ...input.config, locale: input.locale };
  const result = await jatsDocument({
    chapters: input.chapters.map((c) => ({ id: c.id, markdown: c.markdown })),
    config,
    ...(input.start ? { start: input.start } : {}),
    resources: input.resources,
    resourceBytes: (id) => files.get(id),
    rasterize: (bytes, format, w, h) => rasterizeFigure(bytes, format, w, h, input.rasterizeSvg),
    jats: options.settings,
  });
  input.onProgress('package', 0, 1);
  const name = input.baseName;
  const enc = (s: string) => new TextEncoder().encode(s);
  switch (options.output) {
    case 'crossref': {
      const doi = result.article.doi;
      const c = options.crossref;
      if (!doi || !c) throw new Error(JATS_NO_DOI);
      const xml = crossrefDeposit(result.article, {
        depositor: { name: c.depositorName, email: c.depositorEmail },
        registrant: c.registrant,
        resourceUrl: c.resourceUrl ?? `https://doi.org/${doi}`,
        references: result.references,
        abstract: result.abstract,
      });
      return { bytes: enc(xml), fileName: `${name}-crossref.xml`, mime: 'application/xml', result };
    }
    case 'pmc':
    case 'meca':
      return {
        bytes: jatsPackage(result, { kind: options.output, name, ...(pdf ? { pdf } : {}) }),
        fileName: `${name}-${options.output}.zip`,
        mime: 'application/zip',
        result,
      };
    default:
      // The figures go with the XML, at the paths its `xlink:href`s name.
      return result.assets.length > 0
        ? { bytes: jatsPackage(result, { kind: 'zip', name }), fileName: `${name}.zip`, mime: 'application/zip', result }
        : { bytes: enc(result.xml), fileName: `${name}.xml`, mime: 'application/xml', result };
  }
}

export interface BitsCompiled {
  bytes: Uint8Array;
  fileName: string;
  mime: string;
  warnings: JatsWarning[];
}

/** The book as BITS XML: the .xml, or a .zip with its figures. */
export async function compileBits(input: Omit<JatsCompileInput, 'options' | 'pdf'> & { options: BitsCompileOptions; title?: string }): Promise<BitsCompiled> {
  input.onProgress('inputs', 0, 1);
  const files = await resourceFiles(input.resources);
  input.onProgress('resources', 0, 1);
  const config = input.config.locale ? input.config : { ...input.config, locale: input.locale };
  const result = await bitsDocument({
    chapters: input.chapters.map((c) => ({ id: c.id, markdown: c.markdown })),
    config,
    ...(input.start ? { start: input.start } : {}),
    resources: input.resources,
    resourceBytes: (id) => files.get(id),
    rasterize: (bytes, format, w, h) => rasterizeFigure(bytes, format, w, h, input.rasterizeSvg),
    bits: input.options.settings,
    ...(input.title ? { title: input.title } : {}),
  });
  input.onProgress('package', 0, 1);
  const name = `${input.baseName}-bits`;
  return result.assets.length > 0
    ? { bytes: jatsPackage(result, { kind: 'zip', name }), fileName: `${name}.zip`, mime: 'application/zip', warnings: result.warnings }
    : { bytes: new TextEncoder().encode(result.xml), fileName: `${name}.xml`, mime: 'application/xml', warnings: result.warnings };
}
