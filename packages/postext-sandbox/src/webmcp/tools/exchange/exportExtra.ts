// Export tool (`sandbox_export`) and SCORM / CI export builders, split from
// `tools/library.ts` to keep each module concise.

import { renderToScorm, scormLeaves, scormOrganization, scormTree, treeLeaves, type ScormTreeNode, type ScormWarning } from 'postext-scorm';
import { composeBookMemo } from '../../../book/compose.js';
import { layOutBookPrint } from '../../../book/printChain.js';
import type { DuplicateSource, SandboxState } from '../../../context/SandboxContext.js';
import { ensureConfigFontsLoaded } from '../../../controls/fonts/fontLoader.js';
import { withHyphenationLocale } from '../../../controls/language/hyphenation.js';
import { collectEpubFonts, epubResourceBytes, epubSvgFonts } from '../../../epub/inputs.js';
import { epubMetadataOf, type EpubBookIdentity } from '../../../epub/metadata.js';
import {
  CI_OUTPUTS, CI_PUBLISHING, CI_SYSTEMS, ciWorkflow,
  type CiActionRef, type CiOutput, type CiPublish, type CiSystem, type CiWorkflowOptions,
} from '../../../export/ci/ciWorkflow.js';
import { repositoryStarter } from '../../../export/ci/repositoryStarter.js';
import { slugify } from '../../../panels/resources/slugify.js';
import { POSTEXT_EXTENSION, POSTEXT_MIME, zipBundle } from '../../../presets/zip.js';
import { downloadBytes, exportConfigToJson, exportMarkdownFile, loadScormLeftOut } from '../../../storage/persistence.js';
import type { ScormVersion, ViewportTab } from '../../../types/index.js';
import { SANDBOX_VERSION } from '../../../version.js';
import { chapterOf, dispatchAndWait, whenSettled, type SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { compileFromLibrary, compilesFromLibrary, HTML_EXPORT_PARAMS, JATS_EXPORT_PARAMS } from '../compiledBook.js';
import { engineFallbacksOnScreen } from '../engineFallbacks.js';
import { controlsOf } from '../view.js';
import { IDML_EXPORT_PARAMS, exportIdmlFile } from './idml.js';
import { EMBED_FONTS_PARAM, VARIANT_PARAM, exportWordFile } from './wordEdits.js';

/** Largest file handed back inside a result, in bytes; larger ones are
 *  downloaded. */
export const MAX_DATA_BYTES = 12 * 1024 * 1024;
/** How long a PDF or an EPUB may take to write. */
const GENERATE_TIMEOUT_MS = 10 * 60_000;

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

const messageOf = (err: unknown): string => (err instanceof Error ? err.message : String(err));

/** The language the sample on screen is open in, when `presetId` is that
 *  sample; null otherwise, or while it is not known. */
export function languageOnScreen(s: SandboxState, presetId: string): string | null {
  if (s.activeProjectId !== null || s.activePresetId !== presetId) return null;
  return s.presetApplied?.presetId === presetId ? s.presetApplied.locale ?? null : null;
}

export function toBase64(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(binary);
}

const SCORM_EXPORT_PARAM = {
  type: 'object',
  description: 'scorm: how the SCORM package is built (each left out: the SCORM tab\'s current setting). version: 1.2 or 2004; layout: fixed or reflowable; pick: ids of tree nodes (chapters/headings) to include.',
  properties: {
    version: { type: 'string', enum: ['1.2', '2004'] },
    layout: { type: 'string', enum: ['fixed', 'reflowable'] },
    pick: { type: 'array', items: { type: 'string' }, description: 'Tree node ids (chapters and headings) to include; all other nodes are left out.' },
  },
  additionalProperties: false,
} as const;

const CI_EXPORT_PARAM = {
  type: 'object',
  description: 'ci: continuous-integration workflow or repository starter (each left out: the dialog\'s default). starter: true zips the unpacked book in book/, the workflow, README.md and .gitignore; false (default) returns the workflow YAML alone.',
  properties: {
    host: { type: 'string', enum: [...CI_SYSTEMS], description: 'CI host: github (default), gitlab, bitbucket or azure.' },
    outputs: { type: 'array', items: { type: 'string', enum: [...CI_OUTPUTS] }, description: 'Outputs the build produces (default ["pdf"]).' },
    locales: { type: 'array', items: { type: 'string' }, description: 'Editions to build in CI (default: all editions of a multilingual project, else the book\'s language).' },
    publish: { type: 'string', enum: ['none', 'pages', 'release'], description: 'GitHub/GitLab publishing target: none (default), pages or release.' },
    actionRef: { type: 'string', enum: ['pinned', 'major'], description: 'GitHub Actions ref: pinned (default, @v<version>) or major (@v<major>).' },
    previews: { type: 'boolean', description: 'Comment changed page previews on pull/merge requests (default true).' },
    strict: { type: 'boolean', description: 'Fail checks on warnings too (postext check --strict; default false).' },
    starter: { type: 'boolean', description: 'true: download/return a repository starter .zip (book/, workflow, README, .gitignore); false (default): workflow YAML alone.' },
  },
  additionalProperties: false,
} as const;

const DATA_FORMATS = ['pdf', 'epub', 'html', 'jats', 'bits', 'brf', 'pef', 'scorm', 'ci', 'postext', 'docx', 'idml'] as const;

let scormBuilds = 0;

function scormFileName(title: string, version: ScormVersion): string {
  const base = title.replace(/[^a-z0-9-_]+/gi, '-').replace(/^-+|-+$/g, '');
  return `${base || 'book'}-scorm-${version === '2004' ? '2004' : '12'}.zip`;
}

function resolveBookTarget(
  s: SandboxState,
  other: { kind: 'sample' | 'project'; id: string; language?: string } | undefined,
  defaultName: string,
): { target: DuplicateSource | undefined; name: string; locales?: string[] } {
  if (other?.kind === 'project') {
    const project = s.projects.find((p) => p.id === other.id);
    if (!project) throw new ToolError(`No project with id ${JSON.stringify(other.id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`);
    if (other.language !== undefined) throw new ToolError('A project exports all its languages in one archive; "language" picks among those of a sample.');
    return { target: { kind: 'project', id: project.id }, name: project.name, ...(project.locales ? { locales: project.locales } : {}) };
  }
  if (other) {
    const preset = s.presetSummaries.find((p) => p.id === other.id);
    if (!preset) throw new ToolError(`No sample with id ${JSON.stringify(other.id)}. The samples: ${s.presetSummaries.map((p) => p.id).join(', ')}.`);
    if (!preset.available) throw new ToolError('That sample cannot be loaded right now (its files did not answer).');
    const language = other.language ?? languageOnScreen(s, preset.id) ?? undefined;
    return { target: { kind: 'preset', id: preset.id, ...(language ? { locale: language } : {}) }, name: preset.name, ...(preset.locales ? { locales: preset.locales } : {}) };
  }
  const activeProject = s.activeProjectId ? s.projects.find((p) => p.id === s.activeProjectId) : undefined;
  return { target: undefined, name: defaultName, ...(activeProject?.locales ? { locales: activeProject.locales } : {}) };
}

async function exportScormFile(
  host: SandboxToolHost,
  args: Record<string, unknown>,
  deliver: string,
  maxDataBytes: number,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  await whenSettled(host, { signal });
  const s = host.store.getSnapshot();
  const scormOpt = (args.scorm && typeof args.scorm === 'object' ? args.scorm : {}) as {
    version?: ScormVersion;
    layout?: 'fixed' | 'reflowable';
    pick?: string[];
  };
  const version: ScormVersion = scormOpt.version ?? s.scormVersion;
  const layout: 'fixed' | 'reflowable' = scormOpt.layout ?? s.scormLayout;
  const effectiveConfig = withHyphenationLocale(s.config, s.locale);
  const tree = scormTree(s.chapters.map((c) => ({ markdown: c.markdown, title: c.title })), effectiveConfig);
  const leaves = tree.flatMap(treeLeaves);
  let picked: Set<string>;
  if (scormOpt.pick !== undefined) {
    const nodes = new Map(tree.flatMap(function all(n: ScormTreeNode): [string, ScormTreeNode][] { return [[n.id, n], ...n.children.flatMap(all)]; }));
    const unknown = scormOpt.pick.filter((id) => !nodes.has(id));
    if (unknown.length > 0) throw new ToolError(`Unknown SCORM tree node(s): ${unknown.join(', ')}. Available: ${[...nodes.keys()].join(', ')}.`);
    picked = new Set(scormOpt.pick.flatMap((id) => { const n = nodes.get(id); return n ? treeLeaves(n).map((l) => l.id) : []; }));
  } else {
    const bookKey = s.activeProjectId ?? `preset:${s.activePresetId}`;
    const leftOut = new Set(loadScormLeftOut(bookKey));
    picked = new Set(leaves.map((l) => l.id).filter((id) => !leftOut.has(id)));
  }
  const items = scormOrganization(tree, picked);
  if (items.length === 0) throw new ToolError('Nothing is selected for the SCORM package (all chapters and sections are excluded).');

  const clientId = `webmcp:scorm:${++scormBuilds}`;
  const cancel = () => host.layout.cancel(clientId);
  signal?.addEventListener('abort', cancel, { once: true });
  try {
    await ensureConfigFontsLoaded(effectiveConfig, s.chapters.map((c) => c.markdown)).catch(() => undefined);
    const docs = await layOutBookPrint({
      plan: host.store.getPlan(s),
      chapters: s.chapters,
      resources: s.resources,
      config: effectiveConfig,
      build: (content, cfg, opts) => host.layout.build({ clientId, priority: 'pdf', content, config: cfg, cacheKey: opts.cacheKey }),
    });
    const project = s.activeProjectId ? s.projects.find((p) => p.id === s.activeProjectId) : undefined;
    const preset = project ? undefined : s.presetSummaries.find((p) => p.id === s.activePresetId);
    const identity: EpubBookIdentity | null = project
      ? { kind: 'project', id: project.id, name: project.name }
      : preset ? { kind: 'preset', id: preset.id, locale: s.presetApplied?.locale ?? s.locale, name: preset.name } : null;
    const metadata = epubMetadataOf(composeBookMemo(s.chapters).metadata, effectiveConfig, identity, s.locale);
    const { fonts } = await collectEpubFonts(effectiveConfig, docs, s.chapters.map((c) => c.markdown));
    const warnings: ScormWarning[] = [];
    const bytes = await renderToScorm(docs, {
      version,
      layout,
      items,
      metadata,
      fonts,
      resourceBytes: epubResourceBytes(),
      svgFonts: epubSvgFonts(),
      onWarning: (w) => warnings.push(w),
      signal,
    });
    const file = scormFileName(metadata.title, version);
    const answer = {
      format: 'scorm',
      version,
      layout,
      scos: scormLeaves(items).length,
      file,
      bytes: bytes.byteLength,
      mimeType: 'application/zip',
      ...(warnings.length > 0 ? { warnings } : {}),
    };
    if (deliver === 'data') {
      if (bytes.byteLength > maxDataBytes) throw new ToolError(`The scorm package is ${Math.round(bytes.byteLength / 1048576)} MB, too large to hand back in a result; ask for it as a download.`);
      return { ...answer, base64: toBase64(bytes) };
    }
    downloadBytes(bytes, file, 'application/zip');
    return { ...answer, downloaded: true };
  } catch (err) {
    if (err instanceof ToolError || (err instanceof DOMException && err.name === 'AbortError')) throw err;
    throw new ToolError(`The SCORM package could not be written: ${messageOf(err)}`);
  } finally {
    signal?.removeEventListener('abort', cancel);
  }
}

async function exportCiFile(
  host: SandboxToolHost,
  args: Record<string, unknown>,
  defaultName: string,
  deliver: string,
  maxDataBytes: number,
): Promise<Record<string, unknown>> {
  const s = host.store.getSnapshot();
  const other = args.book as { kind: 'sample' | 'project'; id: string; language?: string } | undefined;
  const resolved = resolveBookTarget(s, other, defaultName);
  const ciOpt = (args.ci && typeof args.ci === 'object' ? args.ci : {}) as {
    host?: CiSystem;
    outputs?: CiOutput[];
    locales?: string[];
    publish?: CiPublish;
    actionRef?: CiActionRef;
    previews?: boolean;
    strict?: boolean;
    starter?: boolean;
  };
  const system: CiSystem = ciOpt.host ?? 'github';
  const defaultLocales = resolved.locales && resolved.locales.length > 1 ? resolved.locales : [];
  const options: CiWorkflowOptions = {
    system,
    version: SANDBOX_VERSION,
    outputs: ciOpt.outputs ?? ['pdf'],
    locales: ciOpt.locales ?? defaultLocales,
    previews: ciOpt.previews ?? true,
    publish: CI_PUBLISHING.includes(system) ? (ciOpt.publish ?? 'none') : 'none',
    strict: ciOpt.strict ?? false,
    ...(ciOpt.actionRef ? { actionRef: ciOpt.actionRef } : {}),
  };
  const workflow = ciWorkflow(options);
  if (ciOpt.starter === true) {
    let delivered: { bytes: Uint8Array; fileName: string } | null = null;
    try {
      await host.store.projectActions.exportProject(resolved.target, {
        deliver: (bundle, base) => {
          const zip = repositoryStarter({ files: bundle.files, manifest: bundle.manifest, name: resolved.name, options });
          delivered = { bytes: zip, fileName: `${base}-repository.zip` };
        },
      });
    } catch (err) {
      throw new ToolError(`The repository starter could not be written: ${messageOf(err)}`);
    }
    if (!delivered) throw new ToolError('The repository starter could not be written.');
    const starterFile = delivered as { bytes: Uint8Array; fileName: string };
    await sleep(50);
    const notice = host.store.getSnapshot().projectNotice;
    const answer = {
      format: 'ci',
      host: system,
      starter: true,
      workflowPath: workflow.path,
      file: starterFile.fileName,
      bytes: starterFile.bytes.byteLength,
      mimeType: 'application/zip',
      ...(other ? { book: other } : {}),
      ...(notice ? { notice } : {}),
    };
    if (deliver === 'data') {
      if (starterFile.bytes.byteLength > maxDataBytes) throw new ToolError(`The repository starter is ${Math.round(starterFile.bytes.byteLength / 1048576)} MB, too large to hand back in a result; ask for it as a download.`);
      return { ...answer, base64: toBase64(starterFile.bytes) };
    }
    downloadBytes(starterFile.bytes, starterFile.fileName, 'application/zip');
    return { ...answer, downloaded: true };
  }
  const bytes = new TextEncoder().encode(workflow.text);
  const file = workflow.path.split('/').pop()!;
  const mime = 'application/yaml';
  const answer = {
    format: 'ci',
    host: system,
    starter: false,
    path: workflow.path,
    file,
    bytes: bytes.byteLength,
    mimeType: mime,
    ...(other ? { book: other } : {}),
  };
  if (deliver === 'data') {
    if (bytes.byteLength > maxDataBytes) throw new ToolError(`The workflow is ${Math.round(bytes.byteLength / 1048576)} MB, too large to hand back in a result; ask for it as a download.`);
    return { ...answer, base64: toBase64(bytes) };
  }
  downloadBytes(bytes, file, mime);
  return { ...answer, downloaded: true };
}

export function exportBookTool(host: SandboxToolHost, bookName: () => string): WebMcpTool {
  const { store } = host;
  const projects = store.projectActions;

  /** The PDF or the EPUB of the book as it is now: the tab is shown, and
   *  its file written again when the book changed since. */
  const generated = async (tab: Extract<ViewportTab, 'pdf' | 'epub'>, signal?: AbortSignal): Promise<{ bytes: Uint8Array; name: string; mime: string }> => {
    if (store.getSnapshot().activeViewport !== tab) await dispatchAndWait(host, { type: 'SET_VIEWPORT', payload: tab });
    const controls = await controlsOf(tab);
    const deadline = Date.now() + GENERATE_TIMEOUT_MS;
    const idle = async (): Promise<void> => {
      // The tab's state follows its last render.
      await sleep(80);
      while (controls.status().generating) {
        if (signal?.aborted) throw new DOMException('Aborted', 'AbortError');
        if (Date.now() > deadline) throw new ToolError(`The ${tab.toUpperCase()} is taking more than ${GENERATE_TIMEOUT_MS / 60_000} minutes; it is still being written in the ${tab} tab.`);
        await sleep(200);
      }
    };
    await whenSettled(host, { signal });
    await idle();
    let status = controls.status();
    if (status.stale || status.error || !controls.file?.()) {
      await controls.regenerate();
      await idle();
      status = controls.status();
    }
    if (status.error) throw new ToolError(`The ${tab.toUpperCase()} could not be written: ${status.error}`);
    const file = controls.file?.();
    if (!file) throw new ToolError(`The ${tab.toUpperCase()} was not written.`);
    return file;
  };

  return {
    name: 'sandbox_export',
    title: 'Sandbox: export the book',
    description: "Write the book on screen to a file: pdf (the chapter on screen or the whole book, print-ready), epub (reflowable, or fixed to the printed pages), postext (the whole project in one archive, to open again or hand to the postext command line), docx (Word or Google Docs: semantic, content only in plain styles; formatted, flowing text with the book's design; or facsimile, the PDF's pages in text boxes; edited in Word, it comes back through sandbox_apply_word_edits), idml (the whole book as an InDesign Markup package, laid out as the PDF is: lines kept or reflowed, text threaded or separate frames, pictures embedded or linked, fonts beside it on request), html (the whole book as one page, its pictures and fonts inside; htmlVersions: true puts every variant on one page with a switcher), jats (the book as a journal article in JATS XML, a PMC or MECA package, or its Crossref deposit: see jats), bits (the whole book in BITS XML, the JATS tag suite for books, zipped with its figures when it has any: see bits), brf or pef (the whole book in braille, as its braille settings say: BRF in North American Braille ASCII for embossers, or PEF), scorm (a SCORM 1.2 or 2004 learning-management package .zip: see scorm), ci (a GitHub/GitLab/Bitbucket/Azure CI workflow YAML, or with starter: true a full repository starter .zip: see ci), markdown (the chapter's source) or config (the design settings as JSON). A postext archive or ci export can also name a book that is not on screen (book): a project as it was last saved, or a sample as it ships, in one of its languages. A pdf, an epub, an html, a jats, a bits, a brf or a pef of a project (book, or the book on screen — including an open sample — for html, jats, bits, brf or pef) is written whole, in the language asked for. The file is downloaded by the reader's browser, or — pdf, epub, html, jats, bits, brf, pef, scorm, ci, postext, docx and idml — handed back base64-encoded with deliver: \"data\". Exporting a pdf or an epub of the book on screen shows that viewer tab.",
    inputSchema: {
      type: 'object',
      properties: {
        format: { type: 'string', enum: ['pdf', 'epub', 'html', 'jats', 'bits', 'brf', 'pef', 'scorm', 'ci', 'postext', 'docx', 'idml', 'markdown', 'config'] },
        scope: { type: 'string', enum: ['chapter', 'book'], description: 'pdf, docx: the chapter on screen or the whole book (default: as the PDF tab stands; docx: book).' },
        epubLayout: { type: 'string', enum: ['reflowable', 'fixed'], description: 'epub: the rendition (default: as the EPUB tab stands).' },
        chapter: { type: ['integer', 'string'], description: 'markdown: the chapter (position from 1, title or id); the one on screen when left out.' },
        deliver: { type: 'string', enum: ['download', 'data'], description: 'download (default) saves the file through the browser; data hands a pdf, an epub, an html, a jats, a bits, a brf, a pef, a scorm, a ci, a postext, a docx or an idml back in the result.' },
        book: {
          type: 'object',
          description: 'postext, ci, pdf, epub, html, jats, bits, brf, pef: another book than the one on screen, exported without opening it, as its row of the Books panel does. A sample is exported as it ships for postext/ci, or from the open sample for html, jats, bits, brf or pef; a pdf or an epub of a book off screen is written of a project only.',
          properties: {
            kind: { type: 'string', enum: ['sample', 'project'] },
            id: { type: 'string', description: 'The id, as sandbox_list_books gives it.' },
            language: { type: 'string', description: 'postext, ci: a sample in several languages, the one to export (the one on screen when the sample is on screen, else the interface language). pdf, epub, html, jats, bits, brf, pef: the edition of the project to write (the one it opens with by default).' },
          },
          required: ['kind', 'id'],
          additionalProperties: false,
        },
        variant: VARIANT_PARAM,
        embedFonts: EMBED_FONTS_PARAM,
        ...HTML_EXPORT_PARAMS,
        ...IDML_EXPORT_PARAMS,
        ...JATS_EXPORT_PARAMS,
        scorm: SCORM_EXPORT_PARAM,
        ci: CI_EXPORT_PARAM,
      },
      required: ['format'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const s = store.getSnapshot();
      const format = args.format as string;
      const deliver = (args.deliver as string | undefined) ?? 'download';
      if (deliver === 'data' && !(DATA_FORMATS as readonly string[]).includes(format)) {
        throw new ToolError(`Only a pdf, an epub, an html, a jats, a bits, a brf, a pef, a scorm, a ci, a postext, a docx or an idml is handed back as data. The ${format} is downloaded; its content is also at hand through ${format === 'markdown' ? 'sandbox_read_text' : format === 'config' ? 'sandbox_get_config' : 'the download'}.`);
      }
      if (args.book !== undefined && format !== 'postext' && format !== 'ci' && !compilesFromLibrary(format, args)) {
        throw new ToolError(`"book" goes with format "postext", "ci", "pdf", "epub", "html", "jats", "bits", "brf" or "pef". A ${format} is written of the book on screen: open the other one first with sandbox_open_book.`);
      }
      if (args.variant !== undefined && format !== 'docx') throw new ToolError('"variant" goes with format "docx".');
      if (args.embedFonts !== undefined && format !== 'docx') throw new ToolError('"embedFonts" goes with format "docx".');
      if (args.htmlVersions !== undefined && format !== 'html') throw new ToolError('"htmlVersions" goes with format "html".');
      const stray = format === 'idml' ? undefined : Object.keys(IDML_EXPORT_PARAMS).find((k) => args[k] !== undefined);
      if (stray) throw new ToolError(`"${stray}" goes with format "idml".`);
      if (args.jats !== undefined && format !== 'jats') throw new ToolError('"jats" goes with format "jats".');
      if (args.bits !== undefined && format !== 'bits') throw new ToolError('"bits" goes with format "bits".');
      if (args.scorm !== undefined && format !== 'scorm') throw new ToolError('"scorm" goes with format "scorm".');
      if (args.ci !== undefined && format !== 'ci') throw new ToolError('"ci" goes with format "ci".');
      if (compilesFromLibrary(format, args) || format === 'pdf' || format === 'epub') {
        let file: { name: string; bytes: Uint8Array; mime: string };
        let about = {};
        if (compilesFromLibrary(format, args)) {
          ({ file, about } = await compileFromLibrary(host, args, format, signal));
        } else {
          if (format === 'pdf' && args.scope !== undefined && args.scope !== s.pdfScope) await dispatchAndWait(host, { type: 'SET_PDF_SCOPE', payload: args.scope as 'chapter' | 'book' });
          if (format === 'epub' && args.epubLayout !== undefined && args.epubLayout !== s.epubLayout) await dispatchAndWait(host, { type: 'SET_EPUB_LAYOUT', payload: args.epubLayout as 'fixed' | 'reflowable' });
          file = await generated(format as 'pdf' | 'epub', signal);
          about = engineFallbacksOnScreen(host);
        }
        const answer = { format, file: file.name, bytes: file.bytes.byteLength, mimeType: file.mime, ...about };
        if (deliver === 'data') {
          if (file.bytes.byteLength > MAX_DATA_BYTES) throw new ToolError(`The ${format} is ${Math.round(file.bytes.byteLength / 1048576)} MB, too large to hand back in a result; ask for it as a download.`);
          return { ...answer, base64: toBase64(file.bytes) };
        }
        downloadBytes(file.bytes, file.name, file.mime);
        return { ...answer, downloaded: true };
      }
      switch (format) {
        case 'postext': {
          const other = args.book as { kind: 'sample' | 'project'; id: string; language?: string } | undefined;
          const { target, name } = resolveBookTarget(s, other, bookName());
          let delivered: { bytes: Uint8Array; fileName: string } | null = null;
          try {
            if (deliver === 'data') {
              await projects.exportProject(target, {
                deliver: (bundle, base) => {
                  delivered = { bytes: zipBundle(bundle.files), fileName: `${base}${POSTEXT_EXTENSION}` };
                },
              });
            } else {
              await projects.exportProject(target);
            }
          } catch (err) {
            throw new ToolError(`The book could not be exported: ${messageOf(err)}`);
          }
          // What the archive had to leave out is said in the Books panel's notice.
          await sleep(50);
          const notice = store.getSnapshot().projectNotice;
          if (deliver === 'data') {
            if (!delivered) throw new ToolError('The book could not be exported as data.');
            const bundleFile = delivered as { bytes: Uint8Array; fileName: string };
            if (bundleFile.bytes.byteLength > MAX_DATA_BYTES) throw new ToolError(`The postext archive is ${Math.round(bundleFile.bytes.byteLength / 1048576)} MB, too large to hand back in a result; ask for it as a download.`);
            return {
              format,
              file: bundleFile.fileName,
              bytes: bundleFile.bytes.byteLength,
              mimeType: POSTEXT_MIME,
              base64: toBase64(bundleFile.bytes),
              ...(other ? { book: other } : {}),
              ...(notice ? { notice } : {}),
            };
          }
          return {
            format,
            downloaded: true,
            file: `${slugify(name) || 'project'}${POSTEXT_EXTENSION}`,
            ...(other ? { book: other } : {}),
            ...(notice ? { notice } : {}),
          };
        }
        case 'scorm':
          return { ...(await exportScormFile(host, args, deliver, MAX_DATA_BYTES, signal)), ...engineFallbacksOnScreen(host) };
        case 'ci':
          return exportCiFile(host, args, bookName(), deliver, MAX_DATA_BYTES);
        case 'docx':
          return { ...(await exportWordFile(host, args, bookName(), MAX_DATA_BYTES, signal)), ...engineFallbacksOnScreen(host) };
        case 'idml':
          return { ...(await exportIdmlFile(host, args, bookName(), MAX_DATA_BYTES, signal)), ...engineFallbacksOnScreen(host) };
        case 'markdown': {
          const { chapter } = chapterOf(s, args.chapter);
          const file = `${slugify(chapter.title) || 'document'}.md`;
          exportMarkdownFile(chapter.id === s.activeChapterId ? s.markdown : chapter.markdown, file);
          return { format, downloaded: true, file };
        }
        case 'config':
          exportConfigToJson(s.config);
          return { format, downloaded: true, file: 'postext-config.json' };
        default:
          throw new ToolError(`Unknown format ${JSON.stringify(format)}.`);
      }
    },
  };
}
