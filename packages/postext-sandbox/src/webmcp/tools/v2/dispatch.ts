// Internal registry of domain handlers that the 27 v2 WebMCP tools dispatch to.
// Keeps domain business logic modular while exposing a lean, consolidated,
// strictly annotation-tiered public tool surface.

import type { SandboxToolHost } from '../../host.js';
import { ToolError, validateArgs, type WebMcpTool } from '../../modelContext.js';
import { bookTools } from '../book.js';
import { chapterStyleTools } from '../chapterStyles.js';
import { checkTools } from '../checks.js';
import { comicTools } from '../comics.js';
import { configTools } from '../config.js';
import { coverTools } from '../cover/coverTools.js';
import { designItemTools } from '../designItems.js';
import { designTools } from '../designs.js';
import { diagramTools } from '../diagrams.js';
import { editionCheckTools } from '../editionChecks.js';
import { idmlTools } from '../exchange/idml.js';
import { partTools } from '../exchange/parts.js';
import { wordTools } from '../exchange/word.js';
import { wordEditTools } from '../exchange/wordEdits.js';
import { findTextTools } from '../findText.js';
import { frameStyleTools } from '../frameStyles.js';
import { glossaryTools } from '../glossary/index.js';
import { historyTools } from '../history.js';
import { labelTools } from '../labels.js';
import { answerTools, libraryTools } from '../library.js';
import { moduleTools } from '../modules.js';
import { pageTools } from '../pages.js';
import { resourceTools } from '../resources.js';
import { viewTools } from '../view.js';
import { viewerCommandTools } from '../viewerCommands.js';

export type InternalHandlers = Map<string, WebMcpTool>;

export function createInternalHandlers(host: SandboxToolHost): InternalHandlers {
  const all: WebMcpTool[] = [
    ...bookTools(host),
    ...pageTools(host),
    ...findTextTools(host),
    ...configTools(host),
    ...chapterStyleTools(host),
    ...designItemTools(host),
    ...designTools(host),
    ...historyTools(host),
    ...frameStyleTools(host),
    ...moduleTools(host),
    ...labelTools(host),
    ...viewTools(host),
    ...viewerCommandTools(host),
    ...resourceTools(host),
    ...diagramTools(host),
    ...glossaryTools(host),
    ...coverTools(host),
    ...comicTools(host),
    ...libraryTools(host),
    ...wordTools(host),
    ...partTools(host),
    ...wordEditTools(host),
    ...idmlTools(host),
    ...answerTools(host),
    ...checkTools(host),
    ...editionCheckTools(host),
  ];
  return new Map(all.map((t) => [t.name, t]));
}

/** Pick defined keys from `args`, optionally renaming keys. */
export function pick(args: Record<string, unknown>, keys: readonly string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const k of keys) {
    if (args[k] !== undefined) out[k] = args[k];
  }
  return out;
}

const V1_ERROR_NAMES: Record<string, string> = {
  sandbox_glossary: 'sandbox_list_assets (kind="glossary")',
  sandbox_list_resources: 'sandbox_list_assets (kind="resources")',
  sandbox_list_fonts: 'sandbox_list_assets (kind="fonts")',
  sandbox_frame_styles: 'sandbox_list_assets (kind="frame_styles")',
  sandbox_modules: 'sandbox_list_assets (kind="modules")',
  sandbox_cover_get: 'sandbox_list_assets (kind="cover")',
  sandbox_search_text: 'sandbox_read_text (action="search")',
  sandbox_write_text: 'sandbox_edit_text (action="write")',
  sandbox_replace_text: 'sandbox_edit_text (action="replace")',
  sandbox_select_text: 'sandbox_edit_text (action="select")',
  sandbox_undo_text: 'sandbox_undo (textOnly=true)',
  sandbox_find_setting: 'sandbox_get_config (action="find")',
  sandbox_chapter_styles: 'sandbox_get_config (action="chapter_styles") / sandbox_manage_design',
  sandbox_open_book: 'sandbox_manage_books (action="open")',
  sandbox_save_book: 'sandbox_manage_books',
  sandbox_answer: 'sandbox_manage_books / sandbox_replace_book',
  sandbox_reset_to_original: 'sandbox_replace_book (action="reset_to_original")',
  sandbox_import_word: 'sandbox_replace_book (action="import_word")',
  sandbox_import_chapters: 'sandbox_replace_book (action="import_chapters")',
  sandbox_import_book: 'sandbox_import (format="postext")',
  sandbox_import_idml: 'sandbox_import (format="idml")',
  sandbox_apply_word_edits: 'sandbox_import (format="word_edits")',
  sandbox_apply_proposal: 'sandbox_edit_layout (action="apply_proposal")',
  sandbox_get_composed_checks: 'sandbox_get_warnings (scope="editions")',
  sandbox_go_to_page: 'sandbox_set_view (goTo={...})',
  sandbox_inspect_pages: 'sandbox_inspect (target="pages")',
  sandbox_inspect_point: 'sandbox_inspect (target="point")',
  sandbox_inspect_comic: 'sandbox_inspect (target="comic")',
  sandbox_list_designs: 'sandbox_list_books (kind="designs")',
  sandbox_word_templates: 'sandbox_list_books (kind="word_templates")',
};

const V1_NAME_RE = new RegExp(`\\b(${Object.keys(V1_ERROR_NAMES).join('|')})\\b`, 'g');

function rewriteErrorText(message: string): string {
  return message.replace(V1_NAME_RE, (m) => V1_ERROR_NAMES[m] ?? m);
}

/** Invoke an internal domain handler after stripping undefined keys and
 *  validating against its own schema so nested shapes (resources, marks,
 *  tables, cover options, etc.) get full actionable ToolError checks. */
export async function invoke(
  handlers: InternalHandlers,
  name: string,
  args: Record<string, unknown>,
  options: { signal?: AbortSignal },
  validate = true,
): Promise<unknown> {
  const tool = handlers.get(name);
  if (!tool) throw new ToolError(`Internal handler ${name} not found.`);
  const clean: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(args)) {
    if (v !== undefined) clean[k] = v;
  }
  if (validate) {
    const problems = validateArgs(tool.inputSchema, clean);
    if (problems.length > 0) throw new ToolError(`Invalid arguments: ${problems.join('; ')}.`);
  }
  try {
    return await tool.execute(clean, options);
  } catch (err) {
    if (err instanceof ToolError) {
      const next = rewriteErrorText(err.message);
      if (next !== err.message) throw new ToolError(next, err.details);
    }
    throw err;
  }
}
