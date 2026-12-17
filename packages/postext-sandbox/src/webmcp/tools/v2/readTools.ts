// Tier 1 (Read-Only): 9 tools with readOnlyHint: true and zero side effects.

import { resolveBrailleConfig, resolveMathConfig } from 'postext';
import { readFormula } from '../../../sidebar/sections/text/mathReading/readFormula.js';
import { WARNING_CATEGORY_ORDER } from '../../../warnings/categories.js';
import type { SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { readArticleMetadata } from './textActions.js';
import { CHAPTER_PARAM, FILE_SCHEMA, RECT_SCHEMA, SCOPE_LAYERS_PARAM, fileParam } from '../schemaHelpers.js';
import { invoke, pick, type InternalHandlers } from './dispatch.js';

export function readOnlyTools(host: SandboxToolHost, h: InternalHandlers): WebMcpTool[] {
  const getState: WebMcpTool = {
    name: 'sandbox_get_state',
    title: 'Sandbox state',
    description: 'Open book, chapters/pages, active view, configScope, conditions, editor selection, warnings count, undo history, and pending question/notice. Start here.',
    inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args, opts) => invoke(h, 'sandbox_get_state', args, opts, false),
  };

  const renderPage: WebMcpTool = {
    name: 'sandbox_render_page',
    title: 'Render page image',
    description: 'Render chapter page(s) as image(s). Address by folio page or 1-based position; supports spread count, crop (0–1), printPreview, trimmed, and finishes (flat/sheen/map).',
    inputSchema: {
      type: 'object',
      properties: {
        chapter: CHAPTER_PARAM,
        page: { type: 'integer', description: 'Printed folio number.' },
        position: { type: 'integer', minimum: 1, description: '1-based page index in chapter.' },
        count: { type: 'integer', minimum: 1, maximum: 4 },
        width: { type: 'integer', minimum: 200, maximum: 3000 },
        format: { type: 'string', enum: ['jpeg', 'png', 'webp'] },
        quality: { type: 'number', minimum: 0.1, maximum: 1 },
        crop: RECT_SCHEMA,
        printPreview: { type: 'boolean' },
        trimmed: { type: 'boolean' },
        finishes: { type: 'string', enum: ['flat', 'sheen', 'map'] },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
    execute: (args, opts) => invoke(h, 'sandbox_render_page', args, opts),
  };

  const renderDiagram: WebMcpTool = {
    name: 'sandbox_render_diagram',
    title: 'Render & measure diagram',
    description: 'Render one code diagram (Mermaid/DOT/D2/PlantUML) by fence/resource id or source+format. Returns scale, printedMm, minStrokePt, minTextPt, nodes, warnings, and PNG or raw SVG.',
    inputSchema: {
      type: 'object',
      properties: {
        id: { type: 'string' },
        chapter: CHAPTER_PARAM,
        source: { type: 'string' },
        format: { type: 'string', enum: ['mermaid', 'dot', 'd2', 'plantuml'] },
        output: { type: 'string', enum: ['png', 'svg'] },
        width: { type: 'string', description: 'column, page, %, or length (e.g. 80mm).' },
        fit: { type: 'string', enum: ['column', 'natural'] },
        theme: { type: 'string' },
        nudge: { type: 'object', description: 'Node nudges in em: { "B": { "x": 1.5, "y": -1 } }.' },
        image: { type: 'boolean' },
        imageWidth: { type: 'integer', minimum: 160, maximum: 2400 },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
    execute: (args, opts) => invoke(h, 'sandbox_render_diagram', args, opts),
  };

  const inspect: WebMcpTool = {
    name: 'sandbox_inspect',
    title: 'Inspect layout, point, comic, or formula',
    description: 'Inspect structured data: target="pages" (outline or page blocks/lines/fill), "point" (hit-test x,y 0–1 + elements stack), "comic" (panels/splitters/balloons), or "formula" (MathML/alt/speech/braille).',
    inputSchema: {
      type: 'object',
      properties: {
        target: { type: 'string', enum: ['pages', 'point', 'comic', 'formula'] },
        chapter: CHAPTER_PARAM,
        page: { type: 'integer' },
        position: { type: 'integer', minimum: 1 },
        x: { type: 'number', minimum: 0, maximum: 1 },
        y: { type: 'number', minimum: 0, maximum: 1 },
        trimmed: { type: 'boolean' },
        comic: { type: ['integer', 'string'], description: '1-based comic index or id.' },
        textLength: { type: 'integer', minimum: 0, maximum: 500 },
        tex: { type: 'string', description: 'formula: LaTeX source.' },
        display: { type: 'boolean', description: 'formula: display mode (default false).' },
        locale: { type: 'string', description: 'formula: speech locale override.' },
      },
      required: ['target'],
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: async (args, opts) => {
      switch (args.target) {
        case 'pages':
          return invoke(h, 'sandbox_inspect_pages', pick(args, ['chapter', 'page', 'position']), opts);
        case 'point':
          return invoke(h, 'sandbox_inspect_point', { ...pick(args, ['chapter', 'page', 'position', 'x', 'y', 'trimmed']), select: false }, opts);
        case 'comic':
          return invoke(h, 'sandbox_inspect_comic', pick(args, ['chapter', 'page', 'position', 'comic', 'textLength']), opts);
        case 'formula': {
          if (typeof args.tex !== 'string' || !args.tex.trim()) throw new ToolError('target "formula" requires tex (LaTeX source).');
          const s = host.store.getSnapshot();
          const math = resolveMathConfig(s.config.math);
          const braille = resolveBrailleConfig(s.config.braille, s.config.locale ?? s.locale);
          const locale = (args.locale as string | undefined) ?? math.speech.locale ?? s.config.locale ?? s.locale;
          const reading = await readFormula(args.tex, args.display === true, {
            ...(math.macros ? { macros: math.macros } : {}),
            altText: math.altText,
            locale,
            style: math.speech.style,
            brailleCode: braille.code,
            brailleMath: braille.mathCode,
          });
          return { tex: args.tex, display: args.display === true, locale, ...reading };
        }
        default:
          throw new ToolError(`Unknown target ${JSON.stringify(args.target)}.`);
      }
    },
  };

  const readText: WebMcpTool = {
    name: 'sandbox_read_text',
    title: 'Read, search, or inspect chapter text',
    description: 'Read chapter Markdown (action="read", numbered lines), search text with optional rendered pages (action="search"), or read/validate structured article: front matter (action="article").',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['read', 'search', 'article'] },
        chapter: CHAPTER_PARAM,
        fromLine: { type: 'integer', minimum: 1 },
        toLine: { type: 'integer', minimum: 1 },
        plain: { type: 'boolean' },
        query: { type: 'string', description: 'search: text or regex.' },
        scope: { type: 'string', enum: ['chapter', 'book'] },
        pages: { type: 'boolean', description: 'search: include rendered page positions.' },
        matchCase: { type: 'boolean' },
        wholeWord: { type: 'boolean' },
        ignoreAccents: { type: 'boolean' },
        regex: { type: 'boolean' },
        limit: { type: 'integer', minimum: 1, maximum: 500 },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args, opts) => {
      const action = (args.action as string | undefined) ?? (args.query !== undefined ? 'search' : 'read');
      if (action === 'search') {
        const mapped = pick(args, ['query', 'chapter', 'pages', 'matchCase', 'wholeWord', 'ignoreAccents', 'regex', 'limit']);
        if (args.scope === 'book') delete mapped.chapter;
        else if (args.scope === 'chapter' && mapped.chapter === undefined) mapped.chapter = host.store.getSnapshot().activeChapterId;
        return invoke(h, 'sandbox_search_text', mapped, opts);
      }
      if (action === 'article') return readArticleMetadata(host, args.chapter);
      return invoke(h, 'sandbox_read_text', pick(args, ['chapter', 'fromLine', 'toLine', 'plain']), opts);
    },
  };

  const getConfig: WebMcpTool = {
    name: 'sandbox_get_config',
    title: 'Read or search configuration',
    description: 'Read config by path/section (action="get", returns set+effective), search settings (action="find"), list chapter styles (action="chapter_styles"), or preview CJK/Arabic defaults (action="language_defaults").',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['get', 'find', 'chapter_styles', 'language_defaults'] },
        path: { type: 'string', description: 'get: dot path (e.g. bodyText.fontSize, headings.levels[level=2]).' },
        effective: { type: 'boolean' },
        scope: SCOPE_LAYERS_PARAM,
        chapterStyle: { type: 'string' },
        query: { type: 'string', description: 'find: keyword.' },
        limit: { type: 'integer', minimum: 1, maximum: 100 },
        language: { type: 'string', enum: ['chinese', 'japanese', 'arabic'], description: 'language_defaults: writing system.' },
        locale: { type: 'string' },
        vertical: { type: 'boolean' },
        book: { type: 'string', enum: ['vertical', 'horizontal'] },
        faces: { type: 'string', enum: ['modern', 'classical'] },
        include: { type: 'array', items: { type: 'string' } },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
    execute: (args, opts) => {
      const action = (args.action as string | undefined) ?? (args.query !== undefined ? 'find' : 'get');
      if (action === 'find') return invoke(h, 'sandbox_find_setting', pick(args, ['query', 'limit']), opts);
      if (action === 'chapter_styles') return invoke(h, 'sandbox_chapter_styles', { action: 'list' }, opts);
      if (action === 'language_defaults') {
        return invoke(h, 'sandbox_language_defaults', { ...pick(args, ['language', 'locale', 'vertical', 'book', 'faces', 'include']), apply: false }, opts);
      }
      return invoke(h, 'sandbox_get_config', pick(args, ['path', 'effective', 'scope', 'chapterStyle']), opts);
    },
  };

  const getWarnings: WebMcpTool = {
    name: 'sandbox_get_warnings',
    title: 'Run book & edition checks',
    description: 'Run checks on active chapter, whole book (scope="book"), or composed pages across editions (scope="editions"). Covers typesetting, design, contrast, preflight, and JATS.',
    inputSchema: {
      type: 'object',
      properties: {
        scope: { type: 'string', enum: ['chapter', 'book', 'editions'] },
        chapter: CHAPTER_PARAM,
        category: { type: 'string', enum: WARNING_CATEGORY_ORDER },
        language: { type: 'string', description: 'editions: filter one locale.' },
        limit: { type: 'integer', minimum: 1, maximum: 500 },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args, opts) => {
      if (args.scope === 'editions') return invoke(h, 'sandbox_get_composed_checks', pick(args, ['language', 'limit']), opts);
      return invoke(h, 'sandbox_get_warnings', pick(args, ['chapter', 'scope', 'category', 'limit']), opts);
    },
  };

  const listAssets: WebMcpTool = {
    name: 'sandbox_list_assets',
    title: 'List or inspect book assets',
    description: 'Inspect book assets: kind="resources" (pass id for detail), "fonts" (catalogue/custom + fontVariations), "frame_styles" (usage & merges), "modules", "glossary", or "cover" (sheet/slots/checks/listing).',
    inputSchema: {
      type: 'object',
      properties: {
        kind: { type: 'string', enum: ['resources', 'fonts', 'frame_styles', 'modules', 'glossary', 'cover'] },
        id: { type: 'string', description: 'resources: inspect one asset.' },
        search: { type: 'string', description: 'fonts/glossary: filter text.' },
        category: { type: 'string', description: 'fonts: serif|sans-serif|monospace|display|handwriting.' },
        onlyCustom: { type: 'boolean', description: 'fonts: book custom fonts only.' },
        maxFields: { type: 'integer', minimum: 0, maximum: 10 },
        lookOnly: { type: 'boolean', description: 'frame_styles: compare visual look only.' },
        chapter: CHAPTER_PARAM,
        version: { type: 'string', description: 'cover: print version id.' },
        sheet: { type: 'string', enum: ['cover', 'jacket', 'endpaperFront', 'endpaperBack'] },
        limit: { type: 'integer', minimum: 1, maximum: 200 },
      },
      required: ['kind'],
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args, opts) => {
      switch (args.kind) {
        case 'resources':
          return invoke(h, 'sandbox_list_resources', pick(args, ['id']), opts);
        case 'fonts':
          return invoke(h, 'sandbox_list_fonts', pick(args, ['search', 'category', 'onlyCustom', 'limit']), opts);
        case 'frame_styles':
          return invoke(h, 'sandbox_frame_styles', pick(args, ['maxFields', 'lookOnly']), opts);
        case 'modules':
          return invoke(h, 'sandbox_modules', {}, opts);
        case 'glossary':
          return invoke(h, 'sandbox_glossary', args.search !== undefined ? { query: args.search } : {}, opts);
        case 'cover':
          return invoke(h, 'sandbox_cover_get', pick(args, ['version', 'sheet']), opts);
        default:
          throw new ToolError(`Unknown kind ${JSON.stringify(args.kind)}.`);
      }
    },
  };

  const listBooks: WebMcpTool = {
    name: 'sandbox_list_books',
    title: 'List books, designs, templates, or preview import',
    description: 'List samples/projects (kind="books"), saved/built-in designs (kind="designs"), Word import templates (kind="word_templates"), or dry-run inspect an import without mutating (kind="preview_import").',
    inputSchema: {
      type: 'object',
      properties: {
        kind: { type: 'string', enum: ['books', 'designs', 'word_templates', 'preview_import'] },
        id: { type: 'string', description: 'word_templates: get one template by id.' },
        download: { type: 'boolean', description: 'word_templates: download template JSON.' },
        importFormat: { type: 'string', enum: ['postext', 'chapters', 'word', 'idml'], description: 'preview_import: file type.' },
        file: fileParam(),
        files: { type: 'array', items: FILE_SCHEMA, description: 'preview_import chapters: multiple files.' },
        document: { type: 'string', description: 'preview_import idml: package document name.' },
        links: { type: 'array', items: FILE_SCHEMA },
        mapping: { type: 'object' },
        template: { type: ['string', 'object'] },
        destination: { type: 'string', enum: ['book', 'chapter', 'append'] },
        chapter: CHAPTER_PARAM,
        lineBreaks: { type: 'string', enum: ['break', 'paragraph', 'space'] },
        directFormatting: { type: 'string', enum: ['keep', 'ignore'] },
        manualHeadings: { type: 'integer', minimum: 0, maximum: 6 },
        pageBreaks: { type: 'string', enum: ['drop', 'keep'] },
        images: { type: 'boolean' },
        tables: { type: 'boolean' },
        characterSpacing: { type: 'boolean' },
        previewCharacters: { type: 'integer', minimum: 0, maximum: 100000 },
        layout: { type: 'string', enum: ['pages', 'flow'] },
        hidden: { type: 'boolean' },
        pasteboard: { type: 'boolean' },
        nonPrinting: { type: 'boolean' },
        conditions: { type: 'string', enum: ['when', 'visible', 'all'] },
        changes: { type: 'string', enum: ['accept', 'reject'] },
        masters: { type: 'boolean' },
      },
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true, untrustedContentHint: true },
    execute: (args, opts) => {
      const kind = (args.kind as string | undefined) ?? (args.importFormat ? 'preview_import' : 'books');
      if (kind === 'designs') return invoke(h, 'sandbox_list_designs', {}, opts);
      if (kind === 'word_templates') {
        return args.id !== undefined
          ? invoke(h, 'sandbox_word_templates', { action: 'get', id: args.id, ...(args.download !== undefined ? { download: args.download } : {}) }, opts)
          : invoke(h, 'sandbox_word_templates', { action: 'list' }, opts);
      }
      if (kind === 'preview_import') {
        switch (args.importFormat) {
          case 'postext':
            return invoke(h, 'sandbox_import_book', { ...pick(args, ['file']), inspect: true }, opts);
          case 'chapters':
            return invoke(h, 'sandbox_import_chapters', { ...pick(args, ['file', 'files']), inspect: true }, opts);
          case 'word':
            return invoke(h, 'sandbox_import_word', {
              ...pick(args, ['file', 'mapping', 'template', 'destination', 'chapter', 'lineBreaks', 'directFormatting', 'manualHeadings', 'pageBreaks', 'images', 'tables', 'characterSpacing', 'previewCharacters']),
              dryRun: true,
            }, opts);
          case 'idml':
            return invoke(h, 'sandbox_import_idml', { ...pick(args, ['file', 'document', 'layout', 'links', 'hidden', 'pasteboard', 'nonPrinting', 'conditions', 'changes', 'masters']), dryRun: true }, opts);
          default:
            throw new ToolError('preview_import requires importFormat: "postext", "chapters", "word", or "idml".');
        }
      }
      return invoke(h, 'sandbox_list_books', {}, opts);
    },
  };

  return [getState, renderPage, renderDiagram, inspect, readText, getConfig, getWarnings, listAssets, listBooks];
}
