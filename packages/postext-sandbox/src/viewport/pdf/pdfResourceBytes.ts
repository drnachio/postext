// Resource binaries for PDF embedding (RenderToPdfOptions.resourceBytes).
//
// The PDF backend sniffs whatever bytes it gets: bitmaps embed natively, SVG
// markup is emitted as vector paths (recoloured first when
// diagramStyle.singleInk is on) or rasterised when it uses features outside
// the vector subset, and a single-page PDF is embedded verbatim. So the host's
// only decision is which payload represents an SVG resource: its print master
// (`svg.pdfFileId`) when one is attached — unless single-ink mode is on, since
// the recolouring pass only works on SVG markup — and the SVG source otherwise;
// and which represents a bitmap: the TIFF or Photoshop original it was
// imported from (`bitmap.printFileId`) when it has one, its PNG preview
// otherwise, with the preview kept beside it (`previewBytes`) for when the
// original does not decode.

import type { PostextConfig, Resource } from 'postext';
import { resolveDiagramStyleConfig } from 'postext';
import { getBlob } from '../../storage/blobStore.js';

/** Pull every image-bearing resource's bytes from the blob store. Missing
 *  entries are simply absent — the PDF renderer falls back to a placeholder
 *  for those. `previews` holds the PNG preview of each picture printed
 *  from its original. */
export async function buildPdfResourceBytes(
  resources: Resource[],
  config: PostextConfig,
  separateOriginals = false,
): Promise<{ bytes: Map<string, Uint8Array>; previews: Map<string, Uint8Array> }> {
  const singleInk = resolveDiagramStyleConfig(config.diagramStyle).singleInk;
  const out = new Map<string, Uint8Array>();
  const previews = new Map<string, Uint8Array>();
  const load = async (fileId: string): Promise<Uint8Array | null> => {
    const rec = await getBlob(fileId).catch(() => null);
    return rec ? new Uint8Array(rec.bytes) : null;
  };
  if (separateOriginals) {
    // The native writer can open both files, inspect an original and
    // print the screen picture if that original cannot be read.
    const ids = new Set<string>();
    for (const r of resources) {
      if (r.bitmap?.fileId) ids.add(r.bitmap.fileId);
      if (r.bitmap?.printFileId) ids.add(r.bitmap.printFileId);
      if (r.svg?.fileId) ids.add(r.svg.fileId);
      if (!singleInk && r.svg?.pdfFileId) ids.add(r.svg.pdfFileId);
      if (r.video?.poster?.fileId) ids.add(r.video.poster.fileId);
    }
    await Promise.all([...ids].map(async id => {
      const file = await load(id);
      if (file) out.set(id, file);
    }));
    return { bytes: out, previews };
  }
  for (const r of resources) {
    if (r.kind === 'bitmap' && r.bitmap?.fileId && !out.has(r.bitmap.fileId)) {
      const original = r.bitmap.printFileId ? await load(r.bitmap.printFileId) : null;
      const preview = await load(r.bitmap.fileId);
      const bytes = original ?? preview;
      if (bytes) out.set(r.bitmap.fileId, bytes);
      if (original && preview) previews.set(r.bitmap.fileId, preview);
    } else if (r.kind === 'video' && r.video?.poster?.fileId && !out.has(r.video.poster.fileId)) {
      // A video prints as its poster (#454).
      const bytes = await load(r.video.poster.fileId);
      if (bytes) out.set(r.video.poster.fileId, bytes);
    } else if (r.kind === 'svg' && r.svg?.fileId && !out.has(r.svg.fileId)) {
      const master = r.svg.pdfFileId && !singleInk ? await load(r.svg.pdfFileId) : null;
      const bytes = master ?? await load(r.svg.fileId);
      if (bytes) out.set(r.svg.fileId, bytes);
    }
  }
  return { bytes: out, previews };
}
