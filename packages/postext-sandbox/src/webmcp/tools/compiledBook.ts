// `sandbox_export` of a project compiled as its row of the Books panel
// does (#1526): a PDF, an HTML page or an EPUB 3 of a book that need not
// be on screen, in one of its languages, laid out apart from the book on
// screen.

import type { CompiledFormat } from '../../export/compileBook.js';
import { isCompileCancelled } from '../../export/compileStore.js';
import {
  BITS_VERSIONS, bitsCompileOptions, crossrefProblems, DEFAULT_JATS_CHOICES, jatsCompileOptions, JATS_FIGURES, JATS_MATH, JATS_NO_DOI, JATS_OUTPUTS, JATS_PROFILES,
  JATS_REFERENCES, JATS_TAG_SETS, JATS_VERSIONS, type JatsChoices,
} from '../../export/jats/jatsOptions.js';
import type { SandboxToolHost } from '../host.js';
import { ToolError } from '../modelContext.js';

/** Whether `sandbox_export` compiles from the Books panel: an html, a
 *  jats, a bits, a brf or a pef, or a pdf or an epub of a `book`. */
export const compilesFromLibrary = (format: string, args: Record<string, unknown>): format is CompiledFormat =>
  format === 'html' || format === 'jats' || format === 'bits' || format === 'brf' || format === 'pef' || (args.book !== undefined && (format === 'pdf' || format === 'epub'));

/** `sandbox_export`'s `jats` parameter (#1964), as the Books panel's
 *  "Export JATS…" dialog asks it. */
export const JATS_EXPORT_PARAMS = {
  jats: {
    type: 'object',
    description: 'jats: how the article is written (each left out: the dialog\'s default). output: xml (the XML, zipped with its figures when it has any), pmc (PubMed Central package with the book\'s PDF), meca (NISO MECA package) or crossref (the Crossref deposit of the article\'s DOI, which needs crossref.depositorName, depositorEmail and registrant). The answer lists the writer\'s and the checks\' warnings.',
    properties: {
      output: { type: 'string', enum: [...JATS_OUTPUTS] },
      tagSet: { type: 'string', enum: [...JATS_TAG_SETS] },
      version: { type: 'string', enum: [...JATS_VERSIONS] },
      profile: { type: 'string', enum: [...JATS_PROFILES] },
      math: { type: 'string', enum: [...JATS_MATH] },
      references: { type: 'string', enum: [...JATS_REFERENCES], description: 'both: structured and as the citation style prints them; element: structured; mixed: as printed.' },
      figures: { type: 'string', enum: [...JATS_FIGURES] },
      crossref: {
        type: 'object',
        properties: {
          depositorName: { type: 'string' },
          depositorEmail: { type: 'string' },
          registrant: { type: 'string' },
          resourceUrl: { type: 'string', description: 'The article\'s landing page (default: its DOI link).' },
        },
        additionalProperties: false,
      },
    },
    additionalProperties: false,
  },
  bits: {
    type: 'object',
    description: 'bits: how the book is written in BITS XML (#2005), as the Books panel\'s "Export BITS…" asks it (each left out: the dialog\'s default). The answer lists the writer\'s and the checks\' warnings.',
    properties: {
      version: { type: 'string', enum: [...BITS_VERSIONS] },
      math: { type: 'string', enum: [...JATS_MATH] },
      references: { type: 'string', enum: [...JATS_REFERENCES], description: 'both: structured and as the citation style prints them; element: structured; mixed: as printed.' },
      figures: { type: 'string', enum: [...JATS_FIGURES] },
    },
    additionalProperties: false,
  },
} as const;

/** The dialog's choices from the tool's `jats` argument. */
export function jatsChoicesOf(arg: unknown): JatsChoices {
  const a = (arg && typeof arg === 'object' ? arg : {}) as Partial<Omit<JatsChoices, 'crossref'>> & { crossref?: Partial<JatsChoices['crossref']> };
  const choices: JatsChoices = { ...DEFAULT_JATS_CHOICES, ...a, crossref: { ...DEFAULT_JATS_CHOICES.crossref, ...a.crossref } };
  if (choices.output === 'crossref') {
    const bad = crossrefProblems(choices.crossref);
    if (bad.length > 0) throw new ToolError(`A Crossref deposit needs jats.crossref.depositorName, a valid depositorEmail and registrant (and resourceUrl, if given, as an http(s) address): check ${bad.join(', ')}.`);
  }
  return choices;
}

/** The dialog's choices from the tool's `bits` argument. */
export function bitsChoicesOf(arg: unknown): JatsChoices {
  const a = (arg && typeof arg === 'object' ? arg : {}) as { version?: JatsChoices['bitsVersion'] } & Partial<Pick<JatsChoices, 'math' | 'references' | 'figures'>>;
  const { version, ...rest } = a;
  return { ...DEFAULT_JATS_CHOICES, ...rest, ...(version ? { bitsVersion: version } : {}) };
}

/** Compile the project `args.book` names (the one on screen for an html
 *  without it): the file and what the answer says of it. */
export async function compileFromLibrary(
  host: SandboxToolHost,
  args: Record<string, unknown>,
  format: CompiledFormat,
): Promise<{ file: { name: string; bytes: Uint8Array; mime: string }; about: Record<string, unknown> }> {
  const s = host.store.getSnapshot();
  const other = args.book as { kind: 'sample' | 'project'; id: string; language?: string } | undefined;
  if (args.scope !== undefined) throw new ToolError('"scope" goes with the pdf of the book on screen: a book compiled from the Books panel is written whole.');
  if (other?.kind === 'sample') throw new ToolError(`A ${format} is written of one of the reader's projects. Open the sample (sandbox_open_book) to write it from its tab, or copy it into a project first.`);
  const id = other?.id ?? s.activeProjectId;
  if (!id) throw new ToolError(`A${format === 'html' ? 'n' : ''} ${format} is written of one of the reader's projects: give "book", or open a project first.`);
  if (!s.projects.some((p) => p.id === id)) throw new ToolError(`No project with id ${JSON.stringify(id)}. The projects: ${s.projects.map((p) => `${p.id} (${p.name})`).join(', ') || 'none'}.`);
  try {
    const book = await host.store.projectActions.compile(id, format, {
      ...(other?.language ? { locale: other.language } : {}),
      ...(args.epubLayout ? { epubLayout: args.epubLayout as 'fixed' | 'reflowable' } : {}),
      ...(format === 'jats' ? { jats: jatsCompileOptions(jatsChoicesOf(args.jats)) } : {}),
      ...(format === 'bits' ? { bits: bitsCompileOptions(bitsChoicesOf(args.bits)) } : {}),
    });
    return {
      file: { name: book.fileName, bytes: book.bytes, mime: book.mime },
      about: {
        book: { kind: 'project', id, language: book.locale },
        ...(format === 'jats' || format === 'bits' ? {} : { pages: book.pages }), // braille pages for a brf or a pef
        ...(book.warnings.length > 0 ? { warnings: book.warnings } : {}),
        ...(book.epubNotices && book.epubNotices.length > 0 ? { epubWarnings: book.epubNotices } : {}),
        ...(book.jatsWarnings ? { jatsWarnings: book.jatsWarnings } : {}),
      },
    };
  } catch (err) {
    if (err instanceof Error && err.message === JATS_NO_DOI) throw new ToolError('A Crossref deposit needs the article\'s DOI: set article.doi in the first chapter\'s front matter.');
    if (isCompileCancelled(err)) throw new ToolError(`The ${format} was cancelled before it was written (the reader stopped it, or the book was deleted).`);
    throw new ToolError(`The ${format} could not be written: ${err instanceof Error ? err.message : String(err)}`);
  }
}
