// The books: the samples the Sandbox ships and the reader's own projects,
// and the files a book is exported to.

import { isBundleManifest, pickBundleMeta } from 'postext/bundle';
import { canonicalLocaleTag, starterPresetFor, type Design } from 'postext';
import type { DuplicateSource } from '../../context/SandboxContext.js';
import { storeDesignFiles } from '../../designs/designActions.js';
import { designHostOf } from '../../designs/designHost.js';
import { listDesignEntries, loadDesign } from '../../designs/designSources.js';
import { isDocumentUntouched } from '../../presets/index.js';
import { bundleContentLocales, choosePresetOpen, isEditionOnScreen, sameLocaleTag } from '../../presets/locale.js';
import { readBundleZipManifest } from '../../presets/zip.js';
import { stateReaches } from '../chapterEdits.js';
import { bookPagesSummary, dispatchAndWait, isSettled, whenSettled, type SandboxToolHost } from '../host.js';
import { ToolError, type WebMcpTool } from '../modelContext.js';
import { bookIdentity, fileParam, pendingQuestion } from './book.js';
import { exportBookTool, languageOnScreen, MAX_DATA_BYTES, toBase64 } from './exchange/exportExtra.js';
import { readFileInput, type FileInput } from './resources.js';

export { MAX_DATA_BYTES, toBase64 };

/** How long a cover may take to show in the list of projects. */
const COVER_MS = 800;

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

const messageOf = (err: unknown): string => (err instanceof Error ? err.message : String(err));

/** The languages a `.postext` file carries and the one it is written in,
 *  read from its manifest alone (what the Books panel asks about before
 *  it imports a file in several). */
function bundleLanguages(bytes: Uint8Array): { manifest: Record<string, unknown>; languages: string[]; own: string | null } {
  let manifest: unknown;
  try {
    manifest = readBundleZipManifest(bytes);
  } catch (err) {
    throw new ToolError(`The file is not a .postext book: ${messageOf(err)}.`);
  }
  const { locales, own } = bundleContentLocales(manifest);
  return {
    manifest: typeof manifest === 'object' && manifest !== null ? manifest as Record<string, unknown> : {},
    languages: locales.length > 0 ? locales : own ? [own] : [],
    own,
  };
}

export function libraryTools(host: SandboxToolHost): WebMcpTool[] {
  const { store } = host;
  const projects = store.projectActions;

  const bookName = (): string => {
    const identity = bookIdentity(host);
    return (identity.name as string | null) ?? 'document';
  };

  const listBooks: WebMcpTool = {
    name: 'sandbox_list_books',
    title: 'Sandbox: the books',
    description: "The books the Sandbox can open: the samples it ships (each in one or more languages; one the reader edited keeps their version, and editedLanguages says in which languages) and the reader's own projects, stored in this browser (cover: true on those with a cover picture; languages on those that keep a book in several languages, language being the one that opens). Says which one is on screen.",
    inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: () => {
      const s = store.getSnapshot();
      return {
        onScreen: bookIdentity(host),
        samples: s.presetSummaries.map((p) => {
          const drafts = s.presetDrafts.filter((d) => d.presetId === p.id);
          // A draft kept before its language was recorded names none.
          const editedLanguages = drafts.map((d) => d.locale).filter((l) => l !== '');
          return {
            id: p.id,
            name: p.name,
            ...(p.description ? { description: p.description } : {}),
            ...(p.locales?.length ? { languages: p.locales } : p.locale ? { languages: [p.locale] } : {}),
            ...(p.available ? {} : { available: false }),
            ...(s.hiddenPresetIds.includes(p.id) ? { hidden: true } : {}),
            ...(drafts.length > 0 ? { edited: true, ...(editedLanguages.length > 0 ? { editedLanguages } : {}) } : {}),
          };
        }),
        projects: s.projects.map((p) => ({
          id: p.id,
          name: p.name,
          ...(p.description ? { description: p.description } : {}),
          ...(p.locale ? { language: p.locale } : {}),
          // A book imported in several languages keeps them all (#903).
          ...(p.locales ? { languages: p.locales } : {}),
          chapters: p.chapterCount,
          ...(p.thumbnail ? { cover: true } : {}),
          updated: new Date(p.updatedAt).toISOString(),
          ...(p.sourcePresetId ? { madeFrom: p.sourcePresetId } : {}),
        })),
      };
    },
  };

  const openBook: WebMcpTool = {
    name: 'sandbox_open_book',
    title: 'Sandbox: open a book',
    description: "Open another book in the Sandbox: a sample (in one of its languages) or one of the reader's projects. The book on screen is saved first. Answers once the new book is laid out, with its chapters and pages.",
    inputSchema: {
      type: 'object',
      properties: {
        kind: { type: 'string', enum: ['sample', 'project'] },
        id: { type: 'string', description: 'The id, as sandbox_list_books gives it.' },
        language: { type: 'string', description: 'A sample or project in several languages: the one to open (en, es, zh-Hans…). A sample opens in the language of the interface when left out; a project in the language it was left in.' },
      },
      required: ['kind', 'id'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const s = store.getSnapshot();
      if (args.kind === 'sample') {
        const preset = s.presetSummaries.find((p) => p.id === args.id);
        if (!preset) throw new ToolError(`No sample with id ${JSON.stringify(args.id)}. The samples: ${s.presetSummaries.map((p) => p.id).join(', ')}.`);
        if (!preset.available) throw new ToolError('That sample cannot be loaded right now (its files did not answer).');
        const opened = await store.loadPreset(preset.id, args.language as string | undefined);
        if (!opened) throw new ToolError(store.getSnapshot().presetError ?? 'The sample did not open.');
      } else {
        if (!s.projects.some((p) => p.id === args.id)) throw new ToolError(`No project with id ${JSON.stringify(args.id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`);
        const language = args.language as string | undefined;
        const project = s.projects.find((p) => p.id === args.id)!;
        if (language && project.locales) {
          if (!project.locales.some((l) => sameLocaleTag(l, language))) throw new ToolError(`That project has no ${language} edition. Its languages: ${project.locales.join(', ')}.`);
          await projects.switchEdition(project.id, language);
        } else {
          await projects.activate(args.id as string);
        }
      }
      await sleep(50);
      const laidOut = await whenSettled(host, { signal });
      return { opened: bookIdentity(host), laidOut, book: bookPagesSummary(host) };
    },
  };

  const saveBook: WebMcpTool = {
    name: 'sandbox_save_book',
    title: 'Sandbox: make, copy or rename a book',
    description: "Make a project — the reader's own book, kept in this browser — or tend the list of books: new_blank starts an empty book; copy_current keeps the book on screen as a new project (how a sample becomes the reader's own); duplicate copies a sample or a project without opening the original (a sample the reader edited is copied with their edits, unless from says original); rename changes a project's name or description (on a book in several languages the name is the book's in every language, unless thisLanguageOnly); add_language adds a language to a project: the edition on screen is copied into a new edition whose document language is the one in the language field, and that edition is opened, still in the old language's words until translated; set_cover gives a project a cover picture and remove_cover takes it away; hide_sample and show_sample take a sample off the list and put it back. A new book is opened at once.",
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['new_blank', 'copy_current', 'duplicate', 'rename', 'add_language', 'set_cover', 'remove_cover', 'hide_sample', 'show_sample'] },
        kind: { type: 'string', enum: ['sample', 'project'], description: 'duplicate: what the id names.' },
        id: { type: 'string', description: 'duplicate, rename, hide_sample, show_sample: the book. add_language, set_cover, remove_cover: the project (the one on screen when left out).' },
        thisLanguageOnly: { type: 'boolean', description: 'rename a project in several languages: give the name and description to the language on screen only; the others keep the title they show.' },
        language: { type: 'string', description: 'add_language: the tag of the new language (en, es, fr, zh-Hant, ar…), one the book does not have. duplicate a sample: the language to copy. Left out, the one a click on the sample would open: the one on screen, else the interface language, else the language the reader last edited.' },
        from: { type: 'string', enum: ['edited', 'original'], description: 'duplicate a sample: copy the reader\'s edited version in that language (edited; refused when there is none) or the sample as it ships (original). Left out, the edited version when there is one, as the Books panel does.' },
        name: { type: 'string', description: 'new_blank, copy_current, rename: the name.' },
        description: { type: 'string', description: 'rename: the description (empty clears it).' },
        design: { type: 'string', description: 'new_blank: the id of a design from the gallery (as sandbox_list_designs gives it: saved:<id>, builtin:<id> or sample:<id>) to apply to the new blank book.' },
        starter: { type: 'string', enum: ['article'], description: 'new_blank: start the book from a starter preset, as the CLI\'s --preset does. article: one chapter (a paper, a white paper, an RFC, a spec), its running head the document\'s title, paragraphs flush, figures and diagrams floating on the page that cites them.' },
        file: fileParam('set_cover: the picture (PNG, JPEG, WebP, GIF or SVG): where to fetch it (url) or its bytes (base64).'),
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const s = store.getSnapshot();
      const name = (args.name as string | undefined)?.trim();
      if (args.design !== undefined && args.action !== 'new_blank') {
        throw new ToolError('"design" goes with action "new_blank".');
      }
      if (args.starter !== undefined && (args.action !== 'new_blank' || !starterPresetFor(String(args.starter)))) {
        throw new ToolError('"starter" goes with action "new_blank" and is "article".');
      }
      switch (args.action) {
        case 'new_blank':
        case 'copy_current': {
          let design: Design | undefined;
          if (args.action === 'new_blank' && typeof args.design === 'string') {
            const designId = args.design;
            const designHost = designHostOf(host.store);
            const entries = await listDesignEntries(designHost.sources());
            if (!entries.some((e) => e.id === designId)) {
              throw new ToolError(`No design ${JSON.stringify(designId)}. sandbox_list_designs lists them.`);
            }
            try {
              const ready = await loadDesign(designHost.sources(), designId);
              await storeDesignFiles(ready);
              design = ready.design;
            } catch (err) {
              throw new ToolError(`The design ${JSON.stringify(designId)} could not be loaded: ${messageOf(err)}`);
            }
          }
          const id = await projects.create({
            from: args.action === 'new_blank' ? 'blank' : 'current',
            ...(name ? { name } : {}),
            ...(design ? { design } : {}),
            ...(typeof args.starter === 'string' ? { starter: args.starter } : {}),
          });
          await sleep(50);
          const laidOut = await whenSettled(host, { signal });
          return { project: id, ...(typeof args.design === 'string' ? { design: args.design } : {}), opened: bookIdentity(host), laidOut };
        }
        case 'duplicate': {
          if (args.id === undefined || args.kind === undefined) throw new ToolError('duplicate needs the kind and the id of the book to copy.');
          const language = args.language as string | undefined;
          let copied: 'edited' | 'original' | undefined;
          let copy: () => Promise<string>;
          if (args.kind === 'project') {
            if (!s.projects.some((p) => p.id === args.id)) throw new ToolError(`No project with id ${JSON.stringify(args.id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`);
            copy = () => projects.duplicate({ kind: 'project', id: args.id as string });
          } else {
            const preset = s.presetSummaries.find((p) => p.id === args.id);
            if (!preset) throw new ToolError(`No sample with id ${JSON.stringify(args.id)}. The samples: ${s.presetSummaries.map((p) => p.id).join(', ')}.`);
            // What the Books panel copies: the sample as it stands on
            // screen when it is there with edits, else the saved draft a
            // click on it would open, else the original.
            const onScreen = s.activeProjectId === null && preset.id === s.activePresetId;
            const current = languageOnScreen(s, preset.id);
            const drafts = s.presetDrafts.filter((d) => d.presetId === preset.id);
            const choice = choosePresetOpen({ summary: preset, ...(language ? { requested: language } : {}), current: onScreen ? current : null, viewer: s.locale, drafts });
            const editedOnScreen = onScreen && s.storeReady && !isDocumentUntouched(s, s.presetApplied) && (!language || isEditionOnScreen(preset, language, current));
            const original: DuplicateSource = { kind: 'preset', id: preset.id, ...(language ?? current ? { locale: (language ?? current)! } : {}) };
            if (args.from === 'original') {
              copied = 'original';
              copy = () => projects.duplicate(original);
            } else if (editedOnScreen) {
              copied = 'edited';
              copy = () => projects.create({ from: 'current' });
            } else if (choice.draft) {
              const draft = choice.draft;
              copied = 'edited';
              copy = () => projects.duplicate({ ...original, ...(draft.locale ? { locale: draft.locale } : {}), draftKey: draft.key });
            } else if (args.from === 'edited') {
              const edited = drafts.map((d) => d.locale).filter((l) => l !== '');
              throw new ToolError(`The reader has no edited version of ${JSON.stringify(preset.id)}${language ? ` in ${language}` : ''}${edited.length > 0 ? ` (edited: ${edited.join(', ')})` : ''}. from: "original" copies the sample as it ships.`);
            } else {
              copied = 'original';
              copy = () => projects.duplicate(original);
            }
          }
          let id: string;
          try {
            id = await copy();
          } catch (err) {
            throw new ToolError(`The book could not be copied: ${messageOf(err)}`);
          }
          await sleep(50);
          const laidOut = await whenSettled(host, { signal });
          return { project: id, ...(copied ? { copied } : {}), opened: bookIdentity(host), laidOut };
        }
        case 'rename': {
          const id = (args.id as string | undefined) ?? s.activeProjectId;
          if (!id || !s.projects.some((p) => p.id === id)) throw new ToolError('rename works on a project: give its id, or open one (a sample becomes a project with copy_current).');
          const current = s.projects.find((p) => p.id === id)!;
          await projects.rename(id, name ?? current.name, args.description as string | undefined, args.thisLanguageOnly === true ? { edition: true } : undefined);
          return { project: id, name: name ?? current.name, ...(args.thisLanguageOnly === true && current.locales ? { language: current.locale } : {}) };
        }
        case 'add_language': {
          const id = (args.id as string | undefined) ?? s.activeProjectId;
          const project = id ? s.projects.find((p) => p.id === id) : undefined;
          if (!project) {
            throw new ToolError(args.id !== undefined
              ? `No project with id ${JSON.stringify(args.id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`
              : 'add_language works on a project: give its id, or open one (a sample becomes a project with copy_current).');
          }
          const language = (args.language as string | undefined)?.trim();
          if (!language || !canonicalLocaleTag(language)) throw new ToolError('add_language needs "language": the tag of the new language, such as "fr", "zh-Hant" or "ar".');
          let added: boolean;
          try {
            added = await projects.addEdition(project.id, language);
          } catch (err) {
            throw new ToolError(`The language could not be added: ${messageOf(err)}`);
          }
          if (!added) throw new ToolError(`The book already has an edition in ${language}${project.locales ? ` (${project.locales.join(', ')})` : ''}.`);
          await sleep(50);
          const laidOut = await whenSettled(host, { signal });
          return { project: project.id, language, opened: bookIdentity(host), laidOut };
        }
        case 'set_cover':
        case 'remove_cover': {
          const id = (args.id as string | undefined) ?? s.activeProjectId;
          const project = id ? s.projects.find((p) => p.id === id) : undefined;
          if (!project) {
            throw new ToolError(args.id !== undefined
              ? `No project with id ${JSON.stringify(args.id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`
              : 'A cover belongs to a project: give its id, or open one (a sample becomes a project with copy_current).');
          }
          const coverOf = (): string | undefined => store.getSnapshot().projects.find((p) => p.id === project.id)?.thumbnail?.fileId;
          const before = project.thumbnail?.fileId;
          if (args.action === 'remove_cover') {
            if (before === undefined) return { project: project.id, cover: false, changed: false };
            try {
              await projects.setThumbnail(project.id, null);
            } catch (err) {
              throw new ToolError(`The cover could not be removed: ${messageOf(err)}`);
            }
            await stateReaches(host, () => coverOf() === undefined, COVER_MS);
            return { project: project.id, cover: coverOf() !== undefined, changed: coverOf() === undefined };
          }
          if (args.file === undefined) throw new ToolError('set_cover needs the picture as "file" (a url, or its bytes as base64): PNG, JPEG, WebP, GIF or SVG.');
          const file = await readFileInput(args.file as FileInput, signal);
          try {
            await projects.setThumbnail(project.id, file);
          } catch (err) {
            throw new ToolError(`The cover could not be set: ${messageOf(err)}`);
          }
          // A picture the Sandbox does not take leaves the cover as it was
          // and says why in the Books panel's notice.
          if (!(await stateReaches(host, () => coverOf() !== before, COVER_MS))) {
            const notice = store.getSnapshot().projectNotice;
            throw new ToolError(`The picture was not taken as the cover (${file.type || 'unknown type'}): a cover is a PNG, JPEG, WebP, GIF or SVG file.${notice ? ` The Books panel says: ${notice}` : ''}`, notice ? { notice } : undefined);
          }
          return { project: project.id, cover: true, changed: true };
        }
        case 'hide_sample':
        case 'show_sample': {
          if (!s.presetSummaries.some((p) => p.id === args.id)) throw new ToolError(`No sample with id ${JSON.stringify(args.id)}.`);
          await dispatchAndWait(host, { type: args.action === 'hide_sample' ? 'HIDE_PRESET' : 'UNHIDE_PRESET', payload: args.id as string });
          return { sample: args.id, hidden: store.getSnapshot().hiddenPresetIds.includes(args.id as string) };
        }
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  const deleteBook: WebMcpTool = {
    name: 'sandbox_delete_book',
    title: 'Sandbox: delete a project',
    description: "Delete one of the reader's projects from this browser, with its chapters, resources and fonts. It cannot be undone (export it first to keep a copy). A sample cannot be deleted, only hidden.",
    inputSchema: {
      type: 'object',
      properties: { id: { type: 'string', description: 'The project\'s id.' } },
      required: ['id'],
      additionalProperties: false,
    },
    annotations: { consequentialHint: true },
    execute: async (args) => {
      const project = store.getSnapshot().projects.find((p) => p.id === args.id);
      if (!project) throw new ToolError(`No project with id ${JSON.stringify(args.id)}.`);
      await projects.remove(project.id);
      await sleep(50);
      return { deleted: project.id, name: project.name, onScreen: bookIdentity(host) };
    },
  };

  const importBook: WebMcpTool = {
    name: 'sandbox_import_book',
    title: 'Sandbox: import a .postext book',
    description: 'Import a .postext file (a book with its chapters, design, resources and fonts in one archive) as a new project, and open it. A file may carry the book in several languages: the project keeps every one of them (the checks, the language switcher and the side-by-side view of composed pages work on it), and language says which opens first. inspect: true reads the file and answers with them without importing.',
    inputSchema: {
      type: 'object',
      properties: {
        file: {
          type: 'object',
          description: 'The .postext file: where to fetch it (url) or its bytes (base64).',
          properties: { url: { type: 'string' }, base64: { type: 'string' }, fileName: { type: 'string' } },
          additionalProperties: false,
        },
        language: { type: 'string', description: 'A file in several languages: the one to open first (all are kept). The interface language when left out.' },
        inspect: { type: 'boolean', description: 'Read the file and answer with its name and the languages it carries, without importing it.' },
      },
      required: ['file'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const file = await readFileInput(args.file as FileInput, signal);
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (args.inspect) {
        const { manifest, languages, own } = bundleLanguages(bytes);
        return {
          imported: false,
          file: file.name,
          ...(typeof manifest.id === 'string' && manifest.id ? { id: manifest.id } : {}),
          ...(typeof manifest.name === 'string' && manifest.name ? { name: manifest.name } : {}),
          ...(typeof manifest.description === 'string' && manifest.description ? { description: manifest.description } : {}),
          languages,
          // Each edition's own title (`localized.<lang>.name`, #891).
          ...(isBundleManifest(manifest) && Object.values(manifest.localized ?? {}).some((l) => l.name)
            ? { names: Object.fromEntries(languages.map((l) => [l, pickBundleMeta(manifest, l).name])) }
            : {}),
          ...(own ? { writtenIn: own } : {}),
          ...(languages.length > 1 ? { note: 'Import it with language set to one of these.' } : {}),
        };
      }
      let id: string;
      const importWarnings: string[] = [];
      try {
        id = await projects.importBundleBytes(bytes, file.name, {
          ...(args.language ? { locale: args.language as string } : {}),
          onWarning: (m) => importWarnings.push(m),
        });
      } catch (err) {
        throw new ToolError(`The file could not be imported: ${messageOf(err)}`);
      }
      // The languages the reader could have been asked about.
      let languages: string[] = [];
      try {
        languages = bundleLanguages(bytes).languages;
      } catch {
        // The import read the archive its own way.
      }
      await sleep(50);
      const laidOut = await whenSettled(host, { signal });
      return {
        project: id,
        opened: bookIdentity(host),
        ...(languages.length > 1 ? { languages } : {}),
        ...(importWarnings.length > 0 ? { importWarnings } : {}),
        laidOut,
        book: bookPagesSummary(host),
      };
    },
  };

  const exportBook = exportBookTool(host, bookName);

  return [listBooks, openBook, saveBook, deleteBook, importBook, exportBook];
}

/** The tool that answers what the Sandbox asks or tells the reader about
 *  their books. */
export function answerTools(host: SandboxToolHost): WebMcpTool[] {
  const { store } = host;

  const answer: WebMcpTool = {
    name: 'sandbox_answer',
    title: 'Sandbox: answer a question or a notice',
    description: "Answer the dialog the Sandbox opens when a link names a book the reader already has their own version of (sandbox_get_state reports it as question, and ready stays false until it is answered): replaceCopy: false opens the reader's version, as closing the dialog does; replaceCopy: true replaces it with the published one, which deletes their copy and its changes for good — ask the reader first. dismissNotice: true clears the message of the Books panel (notice in sandbox_get_state). Answers with the book on screen afterwards and its pages.",
    inputSchema: {
      type: 'object',
      properties: {
        replaceCopy: { type: 'boolean', description: 'The answer to the pending question: true replaces the reader\'s version with the published book, false keeps theirs.' },
        dismissNotice: { type: 'boolean', description: 'Clear the notice of the Books panel.' },
      },
      additionalProperties: false,
    },
    annotations: { consequentialHint: true },
    execute: async (args, { signal }) => {
      const s = store.getSnapshot();
      if (args.replaceCopy === undefined && args.dismissNotice !== true) {
        throw new ToolError('Nothing to answer: give replaceCopy (true or false) for a pending question, or dismissNotice: true for the notice.');
      }
      const out: Record<string, unknown> = {};
      const question = pendingQuestion(s);
      if (args.replaceCopy !== undefined) {
        if (!question) throw new ToolError('The Sandbox is not asking anything. sandbox_get_state reports a pending question as "question".');
        out.answered = { about: question.about, id: question.id, name: question.name, replaced: args.replaceCopy === true };
      }
      if (args.dismissNotice === true) {
        out.dismissed = s.projectNotice;
        if (s.projectNotice !== null) await dispatchAndWait(host, { type: 'SET_PROJECT_NOTICE', payload: null });
      }
      if (args.replaceCopy !== undefined) {
        store.answerBundleReplace(args.replaceCopy === true);
        // The book the link names opens once the question is answered.
        await sleep(50);
        const laidOut = await whenSettled(host, { signal });
        return { ...out, onScreen: bookIdentity(host), laidOut, book: bookPagesSummary(host) };
      }
      return { ...out, onScreen: bookIdentity(host), laidOut: isSettled(host) };
    },
  };

  return [answer];
}
