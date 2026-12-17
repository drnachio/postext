// Tier 2 (Reversible / Safe Mutating — Part 2): 8 specialized domain tools
// for resources, fonts, glossary, print covers, comics, books, exports, and safe imports.

import type { SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { exportCoverProfiles, importCoverProfiles } from '../cover/coverTools.js';
import { CHAPTER_PARAM, FILE_SCHEMA, POINT_SCHEMA, WAIT_PARAM, fileParam } from '../schemaHelpers.js';
import { invoke, pick, type InternalHandlers } from './dispatch.js';

export function domainEditTools(host: SandboxToolHost, h: InternalHandlers): WebMcpTool[] {
  const saveResource: WebMcpTool = {
    name: 'sandbox_save_resource',
    title: 'Create, update, or rename resource',
    description: 'Create, update, or rename (newId) a resource: image, svg, table, video, score, or diagram. Supports caption, listCaption, note, altText, link, printColor, contour, placement, and marks.',
    inputSchema: {
      type: 'object',
      properties: {
        id: { type: 'string' },
        newId: { type: 'string' },
        updateReferences: { type: 'boolean' },
        type: { type: 'string', description: 'Numbering type id (default: figure|table|video; omit for diagrams or use "figure").' },
        image: fileParam('Bitmap image file.'),
        svg: { type: ['string', 'object'], description: 'Raw SVG markup (or { source }).' },
        table: { type: 'object', description: '{ rows|tsv|cells, style?, columnWidths?, headerRows?, captionPosition?, repeatHeader? }.' },
        video: { type: 'object', description: '{ url|file, poster?, width?, height?, aspectRatio?, title?, player? }.' },
        score: { type: 'object', description: '{ format:"abc"|"musicxml"|"mei"|"humdrum", source|file, style?, staffWidth?, transpose? }.' },
        diagram: { type: 'object', description: '{ format:"mermaid"|"dot"|"d2"|"plantuml", source, theme?, nudge?, reveal? }.' },
        printMaster: { type: ['object', 'null'], description: 'High-res print master file (or null to clear).' },
        resolution: { type: ['number', 'string', 'null'], description: 'Bitmap DPI, "file", or null.' },
        embedFonts: { type: 'boolean', description: 'SVG: embed referenced fonts.' },
        caption: { type: 'string' },
        listCaption: { type: 'string' },
        note: { type: 'string' },
        altText: { type: 'string' },
        link: { type: 'string' },
        printColor: { type: ['object', 'null'], description: 'Print ink/color override or null.' },
        contour: { type: ['object', 'null'], description: 'Wrap/finish contour polygon/shape or null.' },
        placement: { type: 'object', description: '{ position, span, width, shrink, keepTogether, citingPage, pin } (null clears fields).' },
        marks: { type: 'object', description: '{ crop, safeArea, anchors, avoid, faces, svgSymbols } (0–1 image fractions).' },
        fields: { type: 'object', description: 'Extra/custom fields merged onto resource.' },
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    annotations: { untrustedContentHint: true },
    execute: (args, opts) => {
      const mapped = { ...args };
      if (mapped.svg && typeof mapped.svg === 'object' && typeof (mapped.svg as { source?: unknown }).source === 'string') {
        mapped.svg = (mapped.svg as { source: string }).source;
      }
      return invoke(h, 'sandbox_save_resource', mapped, opts);
    },
  };

  const saveFont: WebMcpTool = {
    name: 'sandbox_save_font',
    title: 'Add or update custom book font',
    description: 'Add a custom font file (add), update face weight/style (update_face), rename_family, or set_metadata (fallback, redistributable). Permanent deletion uses sandbox_delete.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['add', 'update_face', 'rename_family', 'set_metadata'] },
        family: { type: 'string' },
        weight: { type: 'integer', minimum: 100, maximum: 900 },
        style: { type: 'string', enum: ['normal', 'italic'] },
        fileName: { type: 'string' },
        file: fileParam('Font file (.woff2/.ttf/.otf).'),
        newFamily: { type: 'string' },
        newWeight: { type: 'integer', minimum: 100, maximum: 900 },
        newStyle: { type: 'string', enum: ['normal', 'italic'] },
        fallback: { type: ['string', 'null'] },
        redistributable: { type: 'boolean' },
        wait: WAIT_PARAM,
      },
      required: ['action', 'family'],
      additionalProperties: false,
    },
    execute: (args, opts) => invoke(h, 'sandbox_save_font', args, opts),
  };

  const editGlossary: WebMcpTool = {
    name: 'sandbox_edit_glossary',
    title: 'Edit book glossary',
    description: 'Undoable glossary edits: save entry (create/update/rename), delete entry, insert :gls{} reference in active chapter, or import from file/Markdown.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['save', 'delete', 'insert', 'import'] },
        id: { type: 'string', description: 'delete/insert: entry id.' },
        entry: { type: 'object', description: 'save: { id, term, description, plural?, symbol?, short?, long?, sort?, see?, seeAlso?, ... }.' },
        originalId: { type: 'string', description: 'save: rename existing entry.' },
        renameUses: { type: 'boolean' },
        variant: { type: 'string', enum: ['gls', 'Gls', 'glspl', 'Glspl', 'short', 'long', 'full'] },
        text: { type: 'string', description: 'import: raw CSV or LaTeX glossary source.' },
        file: fileParam('import: glossary file.'),
        format: { type: 'string', enum: ['csv', 'latex'] },
        chapter: CHAPTER_PARAM,
        conflicts: { type: 'string', enum: ['skip', 'replace'] },
        dryRun: { type: 'boolean' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    annotations: { untrustedContentHint: true },
    execute: (args, opts) => {
      switch (args.action) {
        case 'save':
          return invoke(h, 'sandbox_save_glossary_entry', pick(args, ['entry', 'originalId', 'chapter', 'renameUses', 'wait']), opts);
        case 'delete':
          return invoke(h, 'sandbox_delete_glossary_entry', pick(args, ['id', 'wait']), opts);
        case 'insert':
          return invoke(h, 'sandbox_glossary_insert', pick(args, ['id', 'variant', 'wait']), opts);
        case 'import':
          return invoke(h, 'sandbox_import_glossary', pick(args, ['text', 'file', 'format', 'chapter', 'conflicts', 'dryRun', 'wait']), opts);
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  const editCover: WebMcpTool = {
    name: 'sandbox_edit_cover',
    title: 'Edit print cover & production profiles',
    description: 'Edit print covers: write_text (panel/box slot), sheet_design (book/own/endpapers + patch), set_collection (name/isbn/catalogue/volume), text_box (create/update/remove), or import/export_profiles.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['write_text', 'sheet_design', 'set_collection', 'text_box', 'import_profiles', 'export_profiles'] },
        version: { type: 'string' },
        sheet: { type: 'string', enum: ['cover', 'jacket', 'endpaperFront', 'endpaperBack'] },
        slot: { type: 'string', description: 'write_text: front|back|spine|flapFront|flapBack|pastedown|flyleaf|box name.' },
        text: { type: ['string', 'null'] },
        thisSheetOnly: { type: 'boolean' },
        design: { type: 'string', enum: ['book', 'own', 'endpapers'] },
        patch: { type: 'object' },
        name: { type: 'string', description: 'set_collection or text_box name.' },
        isbn: { type: ['string', 'null'] },
        catalogue: { type: 'array', description: '[{ id, title, resource? }].' },
        volume: { type: ['string', 'null'] },
        rect: { type: ['object', 'null'] },
        anchor: { type: ['object', 'null'] },
        next: { type: ['string', 'null'] },
        maxHeight: { type: ['number', 'null'] },
        fit: { type: ['object', 'null'] },
        rotate: { type: ['number', 'null'] },
        verticalAlign: { type: ['string', 'null'] },
        remove: { type: 'boolean' },
        file: fileParam('import_profiles: .postext-production.json file.'),
        deliver: { type: 'string', enum: ['download', 'data'] },
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => {
      switch (args.action) {
        case 'write_text':
          return invoke(h, 'sandbox_cover_write_text', pick(args, ['slot', 'text', 'thisSheetOnly', 'version', 'sheet']), opts);
        case 'sheet_design':
          return invoke(h, 'sandbox_cover_sheet_design', pick(args, ['version', 'sheet', 'design', 'patch']), opts);
        case 'set_collection':
          return invoke(h, 'sandbox_cover_set_collection', pick(args, ['name', 'isbn', 'catalogue', 'volume']), opts);
        case 'text_box':
          return invoke(h, 'sandbox_cover_text_box', pick(args, ['name', 'rect', 'anchor', 'next', 'maxHeight', 'fit', 'rotate', 'verticalAlign', 'remove', 'version', 'sheet']), opts);
        case 'import_profiles':
          return importCoverProfiles(host, pick(args, ['file']), opts.signal);
        case 'export_profiles':
          return exportCoverProfiles(host, pick(args, ['deliver']));
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  const editComic: WebMcpTool = {
    name: 'sandbox_edit_comic',
    title: 'Edit comic page layout',
    description: 'Direct-manipulation edits on a comic page (saved back to Markdown): move_splitter, split_panel, merge_panel, move_balloon, unpin_balloon, rotate, move_tail, or reset_tail.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['move_splitter', 'split_panel', 'merge_panel', 'move_balloon', 'unpin_balloon', 'rotate', 'move_tail', 'reset_tail'] },
        comic: { type: ['integer', 'string'] },
        chapter: CHAPTER_PARAM,
        splitter: { type: 'integer', minimum: 1 },
        start: { type: 'number', minimum: 0, maximum: 100 },
        end: { type: 'number', minimum: 0, maximum: 100 },
        panel: { type: ['integer', 'string'] },
        direction: { type: 'string', enum: ['rows', 'columns'] },
        balloon: { type: 'integer', minimum: 1 },
        at: POINT_SCHEMA,
        to: POINT_SCHEMA,
        space: { type: 'string', enum: ['picture', 'page'] },
        degrees: { type: 'number' },
        wait: WAIT_PARAM,
      },
      required: ['action', 'comic'],
      additionalProperties: false,
    },
    execute: (args, opts) => invoke(h, 'sandbox_edit_comic', args, opts),
  };

  const manageBooks: WebMcpTool = {
    name: 'sandbox_manage_books',
    title: 'Open & manage books and prompts',
    description: 'Open or manage books & non-destructive prompts: open, new_blank (optional gallery design), copy_current, duplicate, rename, add_language, set_cover, remove_cover, hide_sample, show_sample, save_word_template, dismiss_notice, or keep_copy.',
    inputSchema: {
      type: 'object',
      properties: {
        action: {
          type: 'string',
          enum: [
            'open', 'new_blank', 'copy_current', 'duplicate', 'rename', 'add_language',
            'set_cover', 'remove_cover', 'hide_sample', 'show_sample',
            'save_word_template', 'dismiss_notice', 'keep_copy',
          ],
        },
        kind: { type: 'string', enum: ['sample', 'project'] },
        id: { type: 'string' },
        language: { type: 'string' },
        from: { type: 'string', description: 'add_language: source locale.' },
        name: { type: 'string' },
        description: { type: 'string' },
        thisLanguageOnly: { type: 'boolean' },
        design: { type: 'string', description: 'new_blank: gallery design id.' },
        file: fileParam('set_cover: cover image.'),
        template: { type: 'object', description: 'save_word_template: mapping object.' },
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => {
      switch (args.action) {
        case 'open':
          return invoke(h, 'sandbox_open_book', pick(args, ['kind', 'id', 'language']), opts);
        case 'save_word_template':
          return invoke(h, 'sandbox_word_templates', { action: 'save', ...pick(args, ['name', 'template']) }, opts);
        case 'dismiss_notice':
          return invoke(h, 'sandbox_answer', { dismissNotice: true }, opts);
        case 'keep_copy':
          return invoke(h, 'sandbox_answer', { replaceCopy: false }, opts);
        default:
          return invoke(h, 'sandbox_save_book', pick(args, ['action', 'kind', 'id', 'thisLanguageOnly', 'language', 'from', 'name', 'description', 'design', 'file']), opts);
      }
    },
  };

  const exportBook: WebMcpTool = {
    name: 'sandbox_export',
    title: 'Export book, cover, or CI workflow',
    description: 'Export publication, print cover, or CI starter: pdf, epub, html (htmlVersions switcher), scorm, jats, bits, brf, pef, postext, docx (formatted/semantic/facsimile), idml, cover (pdf/jpeg/png/webp/proof), ci, markdown, or config. deliver="data" returns base64.',
    inputSchema: {
      type: 'object',
      properties: {
        format: {
          type: 'string',
          enum: ['pdf', 'epub', 'html', 'scorm', 'jats', 'bits', 'brf', 'pef', 'postext', 'docx', 'idml', 'cover', 'ci', 'markdown', 'config'],
        },
        scope: { type: 'string', enum: ['chapter', 'book'] },
        deliver: { type: 'string', enum: ['download', 'data'] },
        book: {
          type: 'object',
          description: '{ kind?: "project"|"sample", id, language? }.',
          properties: { kind: { type: 'string', enum: ['sample', 'project'] }, id: { type: 'string' }, language: { type: 'string' } },
          required: ['id'],
          additionalProperties: false,
        },
        htmlVersions: { type: 'boolean', description: 'html: single page with variant switcher.' },
        epubLayout: { type: 'string', enum: ['reflowable', 'fixed'] },
        variant: { type: 'string', enum: ['formatted', 'semantic', 'facsimile'], description: 'docx variant.' },
        embedFonts: { type: 'boolean', description: 'docx: embed fonts (default true).' },
        idml: { type: 'object', description: '{ lines:"keep"|"reflow", spreads:"facing"|"single", images:"embed"|"link", fonts?:boolean, text?:"thread"|"frames" }.' },
        jats: { type: 'object', description: '{ output:"xml"|"pmc"|"meca"|"crossref", tagSet?, version?, profile?, math?, references?, figures?, crossref? }.' },
        bits: { type: 'object', description: '{ version:"2.2"|"2.1", math?, references?, figures? }.' },
        scorm: { type: 'object', description: '{ version:"1.2"|"2004", layout:"fixed"|"reflowable", pick?:string[] }.' },
        cover: { type: 'object', description: '{ output:"pdf"|"jpeg"|"png"|"webp"|"proof", version?, sheet?, zone?, longSide?, dpi?, guides? }.' },
        ci: { type: 'object', description: '{ host:"github"|"gitlab"|"bitbucket"|"azure", outputs?, locales?, publish?, actionRef?, previews?, strict?, starter? }.' },
      },
      required: ['format'],
      additionalProperties: false,
    },
    execute: (args, opts) => {
      if (args.format === 'cover') {
        const c = (args.cover && typeof args.cover === 'object' ? args.cover : {}) as Record<string, unknown>;
        return invoke(h, 'sandbox_cover_export', {
          format: c.output ?? 'pdf',
          ...pick(c, ['version', 'sheet', 'zone', 'longSide', 'dpi', 'guides']),
          ...(args.deliver !== undefined ? { deliver: args.deliver } : {}),
        }, opts);
      }
      const mapped = pick(args, ['format', 'scope', 'deliver', 'book', 'htmlVersions', 'epubLayout', 'variant', 'embedFonts', 'jats', 'bits', 'scorm', 'ci']);
      if (args.idml && typeof args.idml === 'object') {
        const i = args.idml as Record<string, unknown>;
        if (i.lines !== undefined) mapped.idmlLines = i.lines;
        if (i.spreads !== undefined) mapped.idmlSpreads = i.spreads;
        if (i.images !== undefined) mapped.idmlImages = i.images;
        if (i.fonts !== undefined) mapped.idmlFonts = i.fonts;
        if (i.text !== undefined) mapped.idmlText = i.text;
      }
      return invoke(h, 'sandbox_export', mapped, opts);
    },
  };

  const importSafe: WebMcpTool = {
    name: 'sandbox_import',
    title: 'Import book bundle, IDML, or Word edits',
    description: 'Non-destructive/undoable imports: format="postext" (bundle as new project + warnings), "idml" (InDesign/zip package), or "word_edits" (round-trip edits from exported .docx; dryRun supported). Word/chapter replacement uses sandbox_replace_book.',
    inputSchema: {
      type: 'object',
      properties: {
        format: { type: 'string', enum: ['postext', 'idml', 'word_edits'] },
        file: fileParam('File to import.'),
        language: { type: 'string' },
        name: { type: 'string' },
        layout: { type: 'string', enum: ['pages', 'flow'] },
        document: { type: 'string' },
        links: { type: 'array', items: FILE_SCHEMA },
        hidden: { type: 'boolean' },
        pasteboard: { type: 'boolean' },
        nonPrinting: { type: 'boolean' },
        conditions: { type: 'string', enum: ['when', 'visible', 'all'] },
        changes: { type: 'string', enum: ['accept', 'reject'] },
        masters: { type: 'boolean' },
        dryRun: { type: 'boolean' },
        wait: WAIT_PARAM,
      },
      required: ['format', 'file'],
      additionalProperties: false,
    },
    annotations: { untrustedContentHint: true },
    execute: (args, opts) => {
      switch (args.format) {
        case 'postext':
          return invoke(h, 'sandbox_import_book', { ...pick(args, ['file', 'language']), inspect: false }, opts);
        case 'idml':
          return invoke(h, 'sandbox_import_idml', pick(args, ['file', 'document', 'dryRun', 'layout', 'links', 'name', 'language', 'hidden', 'pasteboard', 'nonPrinting', 'conditions', 'changes', 'masters', 'wait']), opts);
        case 'word_edits':
          return invoke(h, 'sandbox_apply_word_edits', pick(args, ['file', 'dryRun', 'wait']), opts);
        default:
          throw new ToolError(`Unknown format ${JSON.stringify(args.format)}.`);
      }
    },
  };

  return [saveResource, saveFont, editGlossary, editCover, editComic, manageBooks, exportBook, importSafe];
}
