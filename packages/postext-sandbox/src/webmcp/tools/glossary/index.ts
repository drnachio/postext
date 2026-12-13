// The book's glossary for agents (#1990): what the Glossary panel lists,
// and its add, change, delete, insert and import, done with the same plans
// (../../../glossary). Every change is a text edit of the chapters that
// hold the entries, steps of the one history sandbox_undo takes back.

import type { GlossaryEntry } from 'postext';
import { bookGlossary } from '../../../glossary/bookGlossary.js';
import { applyGlossaryEdits, glossaryChapters, insertGlossaryUse } from '../../../glossary/applyGlossary.js';
import { defaultGlossaryChapter, planDeleteEntry, planImport, planSaveEntry, type GlossaryPlan, type GlossaryRefusal } from '../../../glossary/glossaryEdits.js';
import { USE_VARIANTS, glossaryFileFormat, parseGlossaryFile, type UseVariant } from '../../../glossary/useMarkup.js';
import { readFileInput, type FileInput } from '../../fileInput.js';
import { chapterOf, type SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { CHAPTER_PARAM, WAIT_PARAM, fileParam, layoutAnswer } from '../book.js';

const REFUSALS: Record<GlossaryRefusal, string> = {
  invalidId: 'An id is one word, without spaces, braces or brackets, and does not start with #.',
  takenId: 'Another entry already has this id. Read the ids with sandbox_glossary.',
  notFound: 'No entry with this id. Read the ids with sandbox_glossary.',
  notEditable: 'The entry is written in a form that cannot be changed in place (a flow map, say). Edit its :::terms block with sandbox_edit_text.',
  noChapter: 'No such chapter.',
};

const STRING = { type: 'string' } as const;
const LIST = { type: ['string', 'array'], items: { type: 'string' }, description: 'Ids of other entries: one, a comma-separated string or a list.' } as const;

const ENTRY_SCHEMA = {
  type: 'object',
  description: 'The entry as postext reads it from a :::terms block. A field set to "" is removed.',
  properties: {
    id: { type: 'string', description: 'The id :gls{id} cites: one word.' },
    kind: { type: 'string', enum: ['term', 'acronym', 'symbol'], description: 'Default: acronym when short is set, symbol when symbol is, else term.' },
    term: STRING, plural: STRING, short: STRING, shortPlural: STRING, long: STRING, longPlural: STRING,
    symbol: { type: 'string', description: 'Inline Markdown, maths included ($\\lambda$).' },
    unit: STRING,
    description: { type: 'string', description: 'The definition, inline Markdown.' },
    sort: STRING, list: STRING, see: LIST, seeAlso: LIST,
    check: { type: 'boolean', description: 'false leaves the entry out of the check for its words written out without :gls (glossaryUnmarkedUse).' },
  },
  required: ['id'],
  additionalProperties: false,
} as const;

const toList = (v: unknown): string[] | undefined => {
  if (typeof v === 'string') return v.split(',').map((s) => s.trim()).filter((s) => s !== '');
  if (Array.isArray(v)) return v.map((s) => String(s).trim()).filter((s) => s !== '');
  return undefined;
};

/** The entry an agent hands over, merged over the one it changes. */
function entryArg(raw: unknown, base?: GlossaryEntry): GlossaryEntry {
  if (typeof raw !== 'object' || raw === null) throw new ToolError('Give entry: { id, … }.');
  const src = raw as Record<string, unknown>;
  const out: Record<string, unknown> = { ...(base ?? {}) };
  for (const [key, value] of Object.entries(src)) {
    if (key === 'check') { if (value === false) out.check = false; else delete out.check; }
    else if (key === 'see' || key === 'seeAlso') out[key] = toList(value);
    else if (value === '' || value === null) delete out[key];
    else if (typeof value === 'string') out[key] = value;
  }
  if (typeof out.id !== 'string') throw new ToolError('The entry needs an id.');
  return out as unknown as GlossaryEntry;
}

function done(host: SandboxToolHost, plan: GlossaryPlan): Extract<GlossaryPlan, { ok: true }> {
  if (!plan.ok) throw new ToolError(REFUSALS[plan.reason]);
  applyGlossaryEdits((a) => host.store.dispatch(a), plan.edits, host.store.getSnapshot().activeChapterId);
  return plan;
}

export function glossaryTools(host: SandboxToolHost): WebMcpTool[] {
  const { store } = host;
  const chapters = () => glossaryChapters(store.getSnapshot());
  const position = (id: string) => store.getSnapshot().chapters.findIndex((c) => c.id === id) + 1;

  const list: WebMcpTool = {
    name: 'sandbox_glossary',
    title: 'Sandbox: the glossary',
    description: 'The terms, abbreviations and symbols the book defines in its :::terms blocks (what the Glossary panel lists): each entry as postext reads it, its kind and headword, the chapter that defines it (position from 1), and its uses (:gls{id} and variants) per chapter, with the offsets of the first one. Also the ids the text uses that no entry defines. With query, only the entries whose id, forms or definition hold it.',
    inputSchema: { type: 'object', properties: { query: { type: 'string', description: 'Words the entries must hold (case-insensitive).' } }, additionalProperties: false },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args) => {
      const g = bookGlossary(chapters());
      const q = typeof args.query === 'string' ? args.query.trim().toLowerCase() : '';
      const entries = g.entries.filter((e) => q === '' || JSON.stringify(e.entry).toLowerCase().includes(q));
      return {
        entries: entries.map((e) => ({
          entry: e.entry,
          kind: e.kind,
          headword: e.headword,
          chapter: e.chapterIndex + 1,
          uses: e.useCount,
          ...(e.uses.length > 0 ? { byChapter: e.uses.map((u) => ({ chapter: u.chapterIndex + 1, uses: u.count, first: u.first })) } : {}),
          ...(e.redefinedIn.length > 0 ? { definedAgainIn: e.redefinedIn.map((i) => i + 1) } : {}),
        })),
        ...(g.undefinedIds.length > 0 ? { usedButUndefined: g.undefinedIds } : {}),
        insertWith: 'sandbox_glossary_insert puts a use at the caret; sandbox_edit_text writes one anywhere.',
      };
    },
  };

  const save: WebMcpTool = {
    name: 'sandbox_save_glossary_entry',
    title: 'Sandbox: add or change a glossary entry',
    description: 'Add an entry to a chapter\'s :::terms block (its last one, in the way it writes its entries, or a new block at the chapter\'s end), or change an entry where it is written (originalId): the given fields replace the entry\'s, "" removes one. The other entries of the block keep every byte. A changed id renames the uses in the text too unless renameUses is false. One step of the history: sandbox_undo takes it back.',
    inputSchema: {
      type: 'object',
      properties: {
        entry: ENTRY_SCHEMA,
        originalId: { type: 'string', description: 'The entry to change. Leave out to add one.' },
        chapter: { ...CHAPTER_PARAM, description: 'Where a new entry goes (position from 1, title or id). Default: the last chapter with a :::terms block, else the one on screen.' },
        renameUses: { type: 'boolean', description: 'With a new id, rewrite :gls{old} to :gls{new} in every chapter (default true).' },
        wait: WAIT_PARAM,
      },
      required: ['entry'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const s = store.getSnapshot();
      const all = chapters();
      const originalId = typeof args.originalId === 'string' ? args.originalId : undefined;
      const base = originalId !== undefined ? bookGlossary(all).entries.find((e) => e.entry.id === originalId)?.entry : undefined;
      if (originalId !== undefined && !base) throw new ToolError(REFUSALS.notFound);
      const entry = entryArg(args.entry, base);
      const chapterId = args.chapter !== undefined ? chapterOf(s, args.chapter).chapter.id : defaultGlossaryChapter(all, s.activeChapterId);
      const plan = done(host, planSaveEntry(all, entry, originalId !== undefined ? { originalId, renameUses: args.renameUses !== false } : { chapterId }));
      return { saved: entry.id, chapter: position(plan.chapterId), ...(plan.renamedUses > 0 ? { renamedUses: plan.renamedUses } : {}), ...(await layoutAnswer(host, args.wait, signal)) };
    },
  };

  const remove: WebMcpTool = {
    name: 'sandbox_delete_glossary_entry',
    title: 'Sandbox: delete a glossary entry',
    description: 'Take an entry out of the :::terms block that writes it. Its uses stay in the text (they print the id and are reported as undefinedTerm). One step of the history: sandbox_undo takes it back.',
    inputSchema: { type: 'object', properties: { id: { type: 'string' }, wait: WAIT_PARAM }, required: ['id'], additionalProperties: false },
    execute: async (args, { signal }) => {
      const id = String(args.id ?? '');
      const uses = bookGlossary(chapters()).entries.find((e) => e.entry.id === id)?.useCount ?? 0;
      const plan = done(host, planDeleteEntry(chapters(), id));
      return { deleted: id, chapter: position(plan.chapterId), usesLeftInText: uses, ...(await layoutAnswer(host, args.wait, signal)) };
    },
  };

  const insert: WebMcpTool = {
    name: 'sandbox_glossary_insert',
    title: 'Sandbox: insert a glossary use at the caret',
    description: 'Insert a use of an entry at the caret of the chapter on screen, as the Glossary panel does: :gls{id}, :Gls (a capital), :glspl / :Glspl (plural), or the short, long or full form of an abbreviation (:gls{id short}). Over a selection, the selected words become the use\'s own words (:gls[words]{id}). The caret ends after it. To write a use elsewhere, use sandbox_edit_text.',
    inputSchema: {
      type: 'object',
      properties: { id: { type: 'string' }, variant: { type: 'string', enum: [...USE_VARIANTS], description: 'Default gls.' }, wait: WAIT_PARAM },
      required: ['id'],
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      const id = String(args.id ?? '');
      if (!bookGlossary(chapters()).entries.some((e) => e.entry.id === id)) throw new ToolError(REFUSALS.notFound);
      const variant = (typeof args.variant === 'string' && (USE_VARIANTS as readonly string[]).includes(args.variant) ? args.variant : 'gls') as UseVariant;
      const s = store.getSnapshot();
      const r = insertGlossaryUse((a) => store.dispatch(a), s, id, variant);
      return { inserted: r?.markup, chapter: position(s.activeChapterId), at: r?.at, ...(await layoutAnswer(host, args.wait, signal)) };
    },
  };

  const importTool: WebMcpTool = {
    name: 'sandbox_import_glossary',
    title: 'Sandbox: import a glossary file',
    description: 'Import the entries of a CSV file (a header row naming the columns: id, kind, term, plural, short, long, shortPlural, longPlural, symbol, unit, description, see, seeAlso, sort, list, or the usual other names such as definition, abbreviation, expansion) or a LaTeX glossaries file (\\newglossaryentry, \\longnewglossaryentry, \\newacronym, \\newabbreviation; LaTeX becomes inline Markdown). New ids go to the chapter\'s last :::terms block, or a new one; ids the book has are kept (conflicts skip, the default) or written over where they stand (replace). dryRun answers what would happen and changes nothing. One step of the history: sandbox_undo takes it back.',
    inputSchema: {
      type: 'object',
      properties: {
        text: { type: 'string', description: 'The file\'s text. Give this or file.' },
        file: fileParam('The file: where to fetch it (url) or its bytes (base64).'),
        format: { type: 'string', enum: ['csv', 'latex'], description: 'Told from the file name or the commands when left out.' },
        chapter: { ...CHAPTER_PARAM, description: 'Where the new entries go. Default: the last chapter with a :::terms block, else the one on screen.' },
        conflicts: { type: 'string', enum: ['skip', 'replace'], description: 'Ids the book already has (default skip).' },
        dryRun: { type: 'boolean' },
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    execute: async (args, { signal }) => {
      let text = typeof args.text === 'string' ? args.text : undefined;
      let fileName: string | undefined;
      if (args.file !== undefined) {
        if (text !== undefined) throw new ToolError('Give text or file, not both.');
        const file = await readFileInput(args.file as FileInput, signal);
        text = await file.text();
        fileName = file.name;
      }
      if (text === undefined) throw new ToolError('Give text or file.');
      const s = store.getSnapshot();
      const all = chapters();
      const chapterId = args.chapter !== undefined ? chapterOf(s, args.chapter).chapter.id : defaultGlossaryChapter(all, s.activeChapterId);
      const format = args.format === 'csv' || args.format === 'latex' ? args.format : glossaryFileFormat(text, fileName);
      const parsed = parseGlossaryFile(text, format);
      const plan = planImport(all, parsed.entries, chapterId, args.conflicts === 'replace' ? 'replace' : 'skip');
      const answer = {
        format,
        chapter: position(chapterId),
        added: plan.added,
        replaced: plan.replaced,
        leftOut: plan.skipped,
        entries: plan.items.map((i) => ({ id: i.entry.id, status: i.status, ...(i.existingChapter !== undefined ? { definedInChapter: i.existingChapter + 1 } : {}) })),
        ...(parsed.notes.length > 0 ? { notRead: parsed.notes } : {}),
      };
      if (args.dryRun === true || plan.edits.length === 0) return { ...answer, changed: false };
      applyGlossaryEdits((a) => store.dispatch(a), plan.edits, s.activeChapterId);
      return { ...answer, changed: true, ...(await layoutAnswer(host, args.wait, signal)) };
    },
  };

  return [list, save, remove, insert, importTool];
}
