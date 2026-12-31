// IDML leaves the same project in either the Manuscript dialog or
// sandbox_export. Keep the controls and ZIP delivery independent of the
// layout worker. The checkout comparison can still supply page trees.
import type { LayoutWorkerHandle } from 'postext/worker';
import { composeBookMemo } from '../book/compose.js';
import { layOutBookPrint, type BookPrintChainInput } from '../book/printChain.js';
import { getConfigFontFamilies } from '../controls/fonts/fontLoader.js';
import { getBlob } from '../storage/blobStore.js';
import { idmlFontWithheld, sandboxIdmlFaces } from './idmlFonts.js';
import {
  DEFAULT_IDML_CHOICES, buildIdmlExport, dataUrlBytes, idmlDelivery, idmlExportConfig, idmlFileIds,
  type IdmlExport, type IdmlExportInput,
} from './idmlExport.js';

export type IdmlProgress = { phase: 'layout'; done: number; total: number } | { phase: 'fonts' } | { phase: 'write' };

export interface IdmlJob extends BookPrintChainInput, Pick<IdmlExportInput, 'title' | 'choices' | 'onWarning'> {
  publish?: LayoutWorkerHandle['publish'];
  signal?: AbortSignal;
  progress?: (p: IdmlProgress) => void;
  /** A headless host can continue without an optional local font file. */
  optionalFaces?: boolean;
}

export async function publishIdml(job: IdmlJob): Promise<IdmlExport & { pages: number }> {
  const { config, chapters, resources, publish, signal, progress, onWarning, title } = job;
  const choices = { ...DEFAULT_IDML_CHOICES, ...job.choices };
  signal?.throwIfAborted();
  if (!publish) {
    const laid = await idmlExportConfig(config, choices.conditions);
    const docs = await layOutBookPrint({
      ...job, config: laid,
      onChapter: (done, total) => progress?.({ phase: 'layout', done, total }),
    });
    signal?.throwIfAborted();
    progress?.({ phase: 'fonts' });
    const wanted = sandboxIdmlFaces(docs);
    const faces = await (job.optionalFaces ? wanted.catch(() => []) : wanted);
    signal?.throwIfAborted();
    progress?.({ phase: 'write' });
    const output = await buildIdmlExport({
      docs, resources, config, title, choices, faces, withheld: idmlFontWithheld, onWarning,
    });
    return { ...output, pages: docs.reduce((n, d) => n + d.pages.length, 0) };
  }

  const { fonts, conditions, ...settings } = choices;
  progress?.({ phase: 'layout', done: 0, total: chapters.length });
  const permitted = fonts ? getConfigFontFamilies(config, chapters.map(c => c.markdown))
    .filter(f => !idmlFontWithheld(f) && !config.customFonts?.some(custom => custom.name === f && custom.redistributable === false)) : [];
  const resourceBytes = new Map<string, Uint8Array>();
  for (const id of idmlFileIds(resources, config, true)) {
    signal?.throwIfAborted();
    if (id.startsWith('data:')) {
      const bytes = dataUrlBytes(id);
      if (bytes) resourceBytes.set(id, bytes);
    } else {
      const blob = await getBlob(id).catch(() => null);
      if (blob) resourceBytes.set(id, new Uint8Array(blob.bytes));
    }
  }
  signal?.throwIfAborted();
  const source = {
    chapters: chapters.map(({ id, title }) => ({ id, title, markdown: composeBookMemo(chapters, id).markdown })),
    resources, start: job.plan.chapters[0]?.continuation,
  };
  const result = await publish({
    format: 'idml', source, config, resourceBytes, conditions, embedFonts: fonts,
    idml: { ...settings, originals: true }, redistributableFamilies: permitted,
    ...(title ? { metadata: { title } } : {}),
  }, { signal, onComposed: () => progress?.({ phase: fonts ? 'fonts' : 'write' }) });
  signal?.throwIfAborted();
  progress?.({ phase: 'write' });
  const withheld = new Set<string>();
  for (const { code, message, details } of result.exportDiagnostics) {
    if (code === 'idml.font.restricted' && typeof details?.family === 'string') withheld.add(details.family);
    else onWarning?.({ code, message });
  }
  const beside = (result.companions ?? []).map(({ name: path, bytes }) => {
    if ((!fonts && path.startsWith('Document fonts/')) || (choices.images !== 'link' && path.startsWith('Links/'))) {
      throw new Error(`Unexpected IDML companion: ${path}`);
    }
    return { path, bytes };
  });
  return { ...idmlDelivery(title, result.bytes, beside, [...withheld]), pages: result.pages };
}
