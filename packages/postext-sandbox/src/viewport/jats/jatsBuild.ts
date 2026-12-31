// The JATS tab's writer (#2006), loaded with the tab or with the first
// article's checks: the JATS or BITS writer run on the page, from the
// Markdown (no layout). The figures' files are read from the blob store
// once per file id (a blob never changes under its id) and the pictures
// drawn as PNG or TIFF are kept by file, size and format, so a keystroke
// rewrites the XML without reading or drawing them again.

import { setCitationEngineLoader, type PostextConfig, type Resource } from 'postext';
import { bitsDocument, jatsDocument, parseXml, type JatsAsset, type JatsRaster, type JatsWarning, type XmlElement } from 'postext/jats';
import { rasterizeSvgWithDom } from 'postext-pdf';
import { getBlob } from '../../storage/blobStore.js';
import { rasterizeFigure } from '../../export/jats/rasterize.js';
import type { JatsBuildSpec } from './jatsInputs.js';
import { jatsWarningTarget, type JatsSourceTarget } from './warningTarget.js';

// The reference list and the citations as the book's citation style
// formats them, as the export writes them.
setCitationEngineLoader(() => import('postext-citeproc/register'));

export interface JatsBuilt {
  kind: 'jats' | 'bits';
  xml: string;
  warnings: JatsWarning[];
  /** Where each warning comes from in the book, in the same order. */
  targets: (JatsSourceTarget | null)[];
  assets: JatsAsset[];
}

function located(kind: 'jats' | 'bits', spec: JatsBuildSpec, r: { xml: string; warnings: JatsWarning[]; assets: JatsAsset[] }): JatsBuilt {
  let root: XmlElement | null = null;
  try {
    root = parseXml(r.xml);
  } catch { /* the checks say so */ }
  return { kind, xml: r.xml, warnings: r.warnings, assets: r.assets, targets: r.warnings.map((w) => jatsWarningTarget(w, spec.chapters, root)) };
}

const bytesById = new Map<string, Uint8Array>();
const idOfBytes = new WeakMap<Uint8Array, string>();
const rasters = new Map<string, Promise<JatsRaster | undefined>>();

async function filesOf(resources: readonly Resource[]): Promise<void> {
  const ids = new Set<string>();
  for (const r of resources) for (const id of [r.bitmap?.fileId, r.bitmap?.printFileId, r.svg?.fileId]) if (id && !bytesById.has(id)) ids.add(id);
  await Promise.all([...ids].map(async (id) => {
    const blob = await getBlob(id).catch(() => null);
    if (!blob) return;
    const bytes = new Uint8Array(blob.bytes);
    bytesById.set(id, bytes);
    idOfBytes.set(bytes, id);
  }));
}

function rasterize(bytes: Uint8Array, format: string, w?: number, h?: number): Promise<JatsRaster | undefined> {
  const id = idOfBytes.get(bytes);
  const draw = () => rasterizeFigure(bytes, format, w, h, rasterizeSvgWithDom).catch(() => undefined);
  if (!id) return draw();
  const key = `${id}|${format}|${w ?? ''}|${h ?? ''}`;
  let known = rasters.get(key);
  if (!known) {
    known = draw();
    rasters.set(key, known);
  }
  return known;
}

/** Write `spec` for the book on screen. */
export async function buildJats(spec: JatsBuildSpec, config: PostextConfig, resources: Resource[], locale: string): Promise<JatsBuilt> {
  await filesOf(resources);
  const withLocale = config.locale ? config : { ...config, locale };
  const common = {
    chapters: spec.chapters,
    ...(spec.start ? { start: spec.start } : {}),
    config: withLocale,
    resources,
    resourceBytes: (id: string) => bytesById.get(id),
    rasterize,
  };
  if (spec.kind === 'bits') {
    const r = await bitsDocument({ ...common, bits: spec.settings, ...(spec.title ? { title: spec.title } : {}) });
    return located('bits', spec, r);
  }
  const r = await jatsDocument({ ...common, jats: spec.settings });
  return located('jats', spec, r);
}
