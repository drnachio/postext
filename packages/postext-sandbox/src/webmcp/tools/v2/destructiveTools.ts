// Tier 3 (Consequential / Irreversible): 2 tools tagged consequentialHint: true.
// Every permanent delete or destructive whole-book overwrite goes through here.

import type { SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { CHAPTER_PARAM, FILE_SCHEMA, WAIT_PARAM, fileParam } from '../schemaHelpers.js';
import { invoke, pick, type InternalHandlers } from './dispatch.js';

export function destructiveTools(_host: SandboxToolHost, h: InternalHandlers): WebMcpTool[] {
  const remove: WebMcpTool = {
    name: 'sandbox_delete',
    title: 'Permanently delete item',
    description: 'Permanently delete a chapter, resource, project book, saved design, custom font (one face or allFaces), or Word import template. Irreversible.',
    inputSchema: {
      type: 'object',
      properties: {
        kind: { type: 'string', enum: ['chapter', 'resource', 'book', 'design', 'font', 'word_template'] },
        chapter: CHAPTER_PARAM,
        id: { type: 'string', description: 'resource/book/design/word_template id.' },
        family: { type: 'string', description: 'font: family name.' },
        weight: { type: 'integer', minimum: 100, maximum: 900 },
        style: { type: 'string', enum: ['normal', 'italic'] },
        fileName: { type: 'string', description: 'font: specific face file.' },
        allFaces: { type: 'boolean', description: 'font: delete every face of family.' },
        wait: WAIT_PARAM,
      },
      required: ['kind'],
      additionalProperties: false,
    },
    annotations: { consequentialHint: true },
    execute: (args, opts) => {
      switch (args.kind) {
        case 'chapter':
          return invoke(h, 'sandbox_remove_chapter', pick(args, ['chapter', 'wait']), opts);
        case 'resource':
          return invoke(h, 'sandbox_delete_resource', pick(args, ['id', 'wait']), opts);
        case 'book':
          return invoke(h, 'sandbox_delete_book', pick(args, ['id']), opts);
        case 'design':
          return invoke(h, 'sandbox_delete_design', { design: args.id }, opts);
        case 'font':
          return invoke(h, 'sandbox_save_font', {
            action: args.allFaces ? 'remove_all' : 'remove',
            ...pick(args, ['family', 'weight', 'style', 'fileName', 'wait']),
          }, opts);
        case 'word_template':
          return invoke(h, 'sandbox_word_templates', { action: 'delete', id: args.id }, opts);
        default:
          throw new ToolError(`Unknown kind ${JSON.stringify(args.kind)}.`);
      }
    },
  };

  const replaceBook: WebMcpTool = {
    name: 'sandbox_replace_book',
    title: 'Reset or replace book content',
    description: 'Destructive/whole-book operations: reset_to_original (sample/config/text), import_word (.docx), import_chapters (.postext/.md merge/replace), or replace_copy (confirm link prompt). Preview first via sandbox_list_books(kind="preview_import").',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['reset_to_original', 'import_word', 'import_chapters', 'replace_copy'] },
        part: { type: 'string', enum: ['all', 'config', 'text', 'chapter'], description: 'reset_to_original target.' },
        sample: { type: 'string', description: 'reset_to_original: sample id.' },
        file: fileParam('import_word/import_chapters: input file.'),
        files: { type: 'array', items: FILE_SCHEMA, description: 'import_chapters: multiple files.' },
        destination: { type: 'string', enum: ['book', 'chapter', 'append'] },
        chapter: CHAPTER_PARAM,
        template: { type: ['string', 'object'] },
        mapping: { type: 'object' },
        lineBreaks: { type: 'string', enum: ['break', 'paragraph', 'space'] },
        directFormatting: { type: 'string', enum: ['keep', 'ignore'] },
        manualHeadings: { type: 'integer', minimum: 0, maximum: 6 },
        pageBreaks: { type: 'string', enum: ['drop', 'keep'] },
        images: { type: 'boolean' },
        tables: { type: 'boolean' },
        characterSpacing: { type: 'boolean' },
        saveTemplateAs: { type: 'string' },
        chapters: { type: 'array', description: 'import_chapters: chapter placement/selection rules.' },
        renames: { type: 'object', description: 'import_chapters: colliding resource renames.' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    annotations: { consequentialHint: true, untrustedContentHint: true },
    execute: (args, opts) => {
      switch (args.action) {
        case 'reset_to_original':
          return invoke(h, 'sandbox_reset_to_original', pick(args, ['part', 'sample']), opts);
        case 'import_word':
          return invoke(h, 'sandbox_import_word', {
            ...pick(args, ['file', 'destination', 'chapter', 'template', 'mapping', 'lineBreaks', 'directFormatting', 'manualHeadings', 'pageBreaks', 'images', 'tables', 'characterSpacing', 'saveTemplateAs', 'wait']),
            dryRun: false,
          }, opts);
        case 'import_chapters':
          return invoke(h, 'sandbox_import_chapters', { ...pick(args, ['file', 'files', 'chapters', 'renames', 'wait']), inspect: false }, opts);
        case 'replace_copy':
          return invoke(h, 'sandbox_answer', { replaceCopy: true }, opts);
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  return [remove, replaceBook];
}
