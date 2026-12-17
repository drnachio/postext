// Tier 2 (Reversible / Safe Mutating — Part 1): 8 core editing, chapter,
// config, design, layout, undo, view, and viewer-command tools.

import type { SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { migrateTextToMarkdown, normalizeChapterGfm, writeArticleMetadata } from './textActions.js';
import { CHAPTER_PARAM, POINT_SCHEMA, SCOPE_LAYERS_PARAM, WAIT_PARAM, fileParam } from '../schemaHelpers.js';
import { invoke, pick, type InternalHandlers } from './dispatch.js';

export function coreEditTools(host: SandboxToolHost, h: InternalHandlers): WebMcpTool[] {
  const editText: WebMcpTool = {
    name: 'sandbox_edit_text',
    title: 'Edit chapter text',
    description: 'Modify chapter Markdown: action="edit" (atomic find/replace pairs), "write" (full markdown/file), "replace" (regex/book-wide, dryRun), "select" (text/line/offset or page x,y), "set_article", "normalize_gfm", or "move_text_to_markdown".',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['edit', 'write', 'replace', 'select', 'set_article', 'normalize_gfm', 'move_text_to_markdown'] },
        chapter: CHAPTER_PARAM,
        edits: {
          type: 'array',
          minItems: 1,
          items: {
            type: 'object',
            properties: { find: { type: 'string' }, replace: { type: 'string' }, all: { type: 'boolean' } },
            required: ['find', 'replace'],
            additionalProperties: false,
          },
        },
        markdown: { type: 'string', description: 'write: replacement Markdown.' },
        file: fileParam('write: .md file.'),
        query: { type: 'string', description: 'replace: search string or regex.' },
        replace: { type: 'string', description: 'replace: replacement text.' },
        scope: { type: 'string', enum: ['chapter', 'book'] },
        matchCase: { type: 'boolean' },
        wholeWord: { type: 'boolean' },
        ignoreAccents: { type: 'boolean' },
        regex: { type: 'boolean' },
        dryRun: { type: 'boolean' },
        text: { type: 'string', description: 'select: passage to highlight.' },
        occurrence: { type: 'integer', minimum: 1 },
        line: { type: 'integer', minimum: 1 },
        toLine: { type: 'integer', minimum: 1 },
        offset: { type: 'integer', minimum: 0 },
        toOffset: { type: 'integer', minimum: 0 },
        openPanel: { type: 'boolean' },
        page: { type: 'integer', description: 'select at point: folio number.' },
        position: { type: 'integer', minimum: 1, description: 'select at point: 1-based page.' },
        x: { type: 'number', minimum: 0, maximum: 1 },
        y: { type: 'number', minimum: 0, maximum: 1 },
        to: POINT_SCHEMA,
        word: { type: 'boolean' },
        level: { type: 'string', description: 'select at point: block|frame|template|design…' },
        trimmed: { type: 'boolean' },
        article: { type: 'object', description: 'set_article: article front-matter object.' },
        form: { type: 'object', description: 'set_article: partial ArticleForm fields.' },
        replaceAll: { type: 'boolean', description: 'set_article: replace entire article block.' },
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    execute: (args, opts) => {
      const action = (args.action as string | undefined)
        ?? (args.markdown !== undefined || args.file !== undefined ? 'write'
          : args.query !== undefined ? 'replace'
            : args.article !== undefined || args.form !== undefined ? 'set_article'
              : 'edit');
      switch (action) {
        case 'edit':
          return invoke(h, 'sandbox_edit_text', pick(args, ['chapter', 'edits', 'wait']), opts);
        case 'write':
          return invoke(h, 'sandbox_write_text', pick(args, ['chapter', 'markdown', 'file', 'wait']), opts);
        case 'replace':
          return invoke(h, 'sandbox_replace_text', pick(args, ['query', 'replace', 'chapter', 'scope', 'matchCase', 'wholeWord', 'ignoreAccents', 'regex', 'dryRun', 'wait']), opts);
        case 'select':
          if (args.x !== undefined || args.y !== undefined) {
            return invoke(h, 'sandbox_inspect_point', { ...pick(args, ['chapter', 'page', 'position', 'x', 'y', 'trimmed', 'word', 'level', 'to']), select: true }, opts);
          }
          return invoke(h, 'sandbox_select_text', pick(args, ['chapter', 'text', 'occurrence', 'line', 'toLine', 'offset', 'toOffset', 'openPanel']), opts);
        case 'set_article':
          return writeArticleMetadata(host, pick(args, ['chapter', 'article', 'form', 'replaceAll', 'wait']), opts.signal);
        case 'normalize_gfm':
          return normalizeChapterGfm(host, pick(args, ['chapter', 'dryRun', 'wait']), opts.signal);
        case 'move_text_to_markdown':
          return migrateTextToMarkdown(host, pick(args, ['dryRun', 'wait']), opts.signal);
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(action)}.`);
      }
    },
  };

  const manageChapters: WebMcpTool = {
    name: 'sandbox_manage_chapters',
    title: 'Organize chapters',
    description: 'Add, rename, move, split (before passage), split_at_headings, merge_with_previous, or switch active chapter. Permanent deletion uses sandbox_delete.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['add', 'rename', 'move', 'split', 'split_at_headings', 'merge_with_previous', 'switch'] },
        chapter: CHAPTER_PARAM,
        title: { type: 'string' },
        markdown: { type: 'string' },
        position: { type: 'integer', minimum: 1 },
        before: { type: 'string', description: 'split: exact passage starting the new chapter.' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => invoke(h, 'sandbox_manage_chapters', args, opts),
  };

  const setConfig: WebMcpTool = {
    name: 'sandbox_set_config',
    title: 'Update design configuration',
    description: 'Update book/edition/chapterStyle config atomically via changes ([{path,value}], null resets), patch (deep merge), replace (whole config), or layerOp ({op:"useGeneral"|"promote"|"useGeneralIn", paths, locale?}). Lengths accept "10.5pt"/number/{value,unit}; colors accept hex/#rrggbbaa/{paletteId}/GradientFill.',
    inputSchema: {
      type: 'object',
      properties: {
        changes: {
          type: 'array',
          minItems: 1,
          items: {
            type: 'object',
            properties: { path: { type: 'string' }, value: {} },
            required: ['path'],
            additionalProperties: false,
          },
        },
        patch: { type: 'object' },
        replace: { type: 'object' },
        layerOp: {
          type: 'object',
          description: '{ op: "useGeneral"|"promote"|"useGeneralIn", paths: string[], locale? }.',
          properties: {
            op: { type: 'string', enum: ['useGeneral', 'promote', 'useGeneralIn'] },
            paths: { type: 'array', items: { type: 'string' }, minItems: 1 },
            locale: { type: 'string' },
          },
          required: ['op', 'paths'],
          additionalProperties: false,
        },
        scope: SCOPE_LAYERS_PARAM,
        chapterStyle: { type: 'string' },
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    execute: (args, opts) => invoke(h, 'sandbox_set_config', args, opts),
  };

  const manageDesign: WebMcpTool = {
    name: 'sandbox_manage_design',
    title: 'Manage designs, styles, defaults & profiles',
    description: 'Design gallery (save/try/end_trial/apply/import/export), chapter styles (create/rename/remove/set_chapter_style), safe asset ops (rename_item/remove_item), language_defaults, print_profile, and save_layout_as_template.',
    inputSchema: {
      type: 'object',
      properties: {
        action: {
          type: 'string',
          enum: [
            'save', 'try', 'end_trial', 'apply', 'import', 'export',
            'create_chapter_style', 'rename_chapter_style', 'remove_chapter_style', 'set_chapter_style',
            'rename_item', 'remove_item', 'language_defaults', 'print_profile', 'save_layout_as_template',
          ],
        },
        design: { type: 'string', description: 'Gallery design id.' },
        name: { type: 'string' },
        description: { type: 'string' },
        parts: { type: 'array', items: { type: 'string' }, description: 'Design panel group ids.' },
        from: { type: 'string', description: 'save: source project id.' },
        outcome: { type: 'string', enum: ['keep', 'discard'], description: 'end_trial outcome.' },
        asChapterStyle: { type: ['string', 'object'], description: 'apply: chapter style name or { id?, name? }.' },
        style: { type: ['string', 'null'], description: 'Chapter style id (null clears).' },
        chapter: CHAPTER_PARAM,
        chapters: { type: 'array', items: { type: ['integer', 'string'] } },
        list: { type: 'string', description: 'rename_item/remove_item: style/template list name.' },
        id: { type: 'string', description: 'rename_item/remove_item: item id or frame name.' },
        to: { type: 'string', description: 'rename_item: new id.' },
        template: { type: 'string', description: 'rename_item templateFrames: template id.' },
        file: fileParam('import/print_profile: design or .icc file.'),
        remove: { type: 'boolean', description: 'print_profile: remove custom ICC profile.' },
        deliver: { type: 'string', enum: ['download', 'data'] },
        language: { type: 'string', enum: ['chinese', 'japanese', 'arabic'] },
        locale: { type: 'string' },
        vertical: { type: 'boolean' },
        book: { type: 'string', enum: ['vertical', 'horizontal'] },
        faces: { type: 'string', enum: ['modern', 'classical'] },
        include: { type: 'array', items: { type: 'string' } },
        page: { type: 'integer' },
        number: { type: 'integer' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => {
      switch (args.action) {
        case 'save':
          return invoke(h, 'sandbox_save_design', pick(args, ['name', 'description', 'parts', 'from']), opts);
        case 'try':
          return invoke(h, 'sandbox_try_design', pick(args, ['design', 'parts']), opts);
        case 'end_trial':
          return invoke(h, 'sandbox_end_design_trial', pick(args, ['outcome']), opts);
        case 'apply': {
          const mapped = pick(args, ['design', 'parts', 'asChapterStyle']);
          if (typeof mapped.asChapterStyle === 'string') mapped.asChapterStyle = { name: mapped.asChapterStyle };
          return invoke(h, 'sandbox_apply_design', mapped, opts);
        }
        case 'import':
          return invoke(h, 'sandbox_import_design', pick(args, ['file']), opts);
        case 'export':
          return invoke(h, 'sandbox_export_design', pick(args, ['design', 'parts', 'name', 'deliver']), opts);
        case 'create_chapter_style':
          return invoke(h, 'sandbox_chapter_styles', { action: 'create', ...pick(args, ['name']) }, opts);
        case 'rename_chapter_style':
          return invoke(h, 'sandbox_chapter_styles', { action: 'rename', ...pick(args, ['style', 'name']) }, opts);
        case 'remove_chapter_style':
          return invoke(h, 'sandbox_chapter_styles', { action: 'remove', ...pick(args, ['style']) }, opts);
        case 'set_chapter_style':
          return invoke(h, 'sandbox_set_chapter_style', pick(args, ['chapter', 'chapters', 'style', 'wait']), opts);
        case 'rename_item':
          return invoke(h, 'sandbox_rename_design_item', pick(args, ['list', 'id', 'to', 'template', 'wait']), opts);
        case 'remove_item':
          return invoke(h, 'sandbox_remove_design_item', pick(args, ['list', 'id', 'wait']), opts);
        case 'language_defaults':
          return invoke(h, 'sandbox_language_defaults', { ...pick(args, ['language', 'locale', 'vertical', 'book', 'faces', 'include', 'wait']), apply: true }, opts);
        case 'print_profile':
          return invoke(h, 'sandbox_print_profile', pick(args, ['file', 'name', 'remove', 'wait']), opts);
        case 'save_layout_as_template':
          return invoke(h, 'sandbox_save_layout_as_template', pick(args, ['chapter', 'page', 'number', 'name']), opts);
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  const editLayout: WebMcpTool = {
    name: 'sandbox_edit_layout',
    title: 'Edit composed pages, modules, labels & proposals',
    description: 'Refine composed pages & box styles: merge_styles, create/rename/insert/extract_module, frames_to_grid, edit_labels (leader/icon/pointer), or apply_proposal (fix frameOverflow/frameCovered/frameOutsideArea).',
    inputSchema: {
      type: 'object',
      properties: {
        action: {
          type: 'string',
          enum: ['merge_styles', 'create_module', 'rename_module', 'insert_module', 'extract_module', 'frames_to_grid', 'edit_labels', 'apply_proposal'],
        },
        groups: { type: 'array', description: 'merge_styles: [{ keep, merge }].' },
        all: { type: 'boolean' },
        maxFields: { type: 'integer', minimum: 0, maximum: 10 },
        lookOnly: { type: 'boolean' },
        keepPlaces: { type: 'boolean' },
        name: { type: 'string' },
        module: { type: 'string' },
        to: { type: 'string' },
        template: { type: 'string' },
        frames: { type: 'array', items: { type: 'string' } },
        frame: { type: 'string' },
        chapter: CHAPTER_PARAM,
        page: { type: 'integer', minimum: 1 },
        check: { type: 'string', enum: ['frameOverflow', 'frameCovered', 'frameOutsideArea'] },
        coveredBy: { type: 'string' },
        proposal: { type: ['integer', 'string'], description: 'apply_proposal: 1-based proposal number or kind.' },
        labelAction: { type: 'string', enum: ['leader', 'icon', 'pointer'] },
        resource: { type: 'string' },
        anchor: { type: 'string' },
        text: { type: 'string' },
        leader: { type: 'string', enum: ['anchor', 'on', 'off'] },
        icon: { type: 'object', description: '{ resource | glyph, font? | line }.' },
        alt: { type: 'string' },
        color: { type: 'string' },
        size: { type: 'number' },
        position: { type: 'string', enum: ['start', 'end'] },
        from: { type: 'string' },
        toFrame: { type: 'string' },
        id: { type: 'string' },
        remove: { type: 'boolean' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => {
      switch (args.action) {
        case 'merge_styles':
          return invoke(h, 'sandbox_merge_styles', pick(args, ['groups', 'all', 'maxFields', 'lookOnly', 'keepPlaces', 'wait']), opts);
        case 'create_module':
          return invoke(h, 'sandbox_create_module', pick(args, ['name']), opts);
        case 'rename_module':
          return invoke(h, 'sandbox_rename_module', pick(args, ['module', 'to', 'wait']), opts);
        case 'insert_module':
          return invoke(h, 'sandbox_insert_module', pick(args, ['module', 'chapter', 'page', 'wait']), opts);
        case 'extract_module':
          return invoke(h, 'sandbox_extract_module', pick(args, ['template', 'frames', 'name', 'chapter', 'wait']), opts);
        case 'frames_to_grid':
          return invoke(h, 'sandbox_frames_to_grid', pick(args, ['template', 'frames', 'chapter', 'wait']), opts);
        case 'edit_labels': {
          const mapped = pick(args, ['resource', 'anchor', 'text', 'leader', 'icon', 'alt', 'color', 'size', 'position', 'template', 'from', 'toFrame', 'id', 'remove', 'wait']);
          return invoke(h, 'sandbox_edit_labels', { ...mapped, action: args.labelAction }, opts);
        }
        case 'apply_proposal':
          return invoke(h, 'sandbox_apply_proposal', pick(args, ['chapter', 'frame', 'check', 'coveredBy', 'page', 'proposal']), opts);
        default:
          throw new ToolError(`Unknown action ${JSON.stringify(args.action)}.`);
      }
    },
  };

  const undo: WebMcpTool = {
    name: 'sandbox_undo',
    title: 'Undo or redo',
    description: 'Undo or redo the last text, design, resource, cover, or glossary step (redo=true reapplies; textOnly=true targets text history only).',
    inputSchema: {
      type: 'object',
      properties: {
        redo: { type: 'boolean' },
        textOnly: { type: 'boolean' },
        chapter: CHAPTER_PARAM,
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    execute: (args, opts) => {
      if (args.textOnly === true) return invoke(h, 'sandbox_undo_text', pick(args, ['chapter', 'redo', 'wait']), opts);
      return invoke(h, 'sandbox_undo', pick(args, ['redo', 'wait']), opts);
    },
  };

  const setView: WebMcpTool = {
    name: 'sandbox_set_view',
    title: 'Control viewport, panels & navigation',
    description: 'Switch viewer/mode/panel/scope/guides/finishes/design scope (configScope, editingChapterStyle, reflowShown), or navigate via goTo ({ step, page, position, text, anchor, contents }).',
    inputSchema: {
      type: 'object',
      properties: {
        viewer: { type: 'string', enum: ['canvas', 'pdf', 'folio', 'html', 'epub', 'scorm', 'jats'] },
        mode: { type: 'string', enum: ['content', 'design'] },
        panel: { type: 'string', enum: ['projects', 'chapters', 'markdown', 'resources', 'glossary', 'fonts', 'config', 'cover', 'warnings', 'none'] },
        sidebarWidth: { type: 'number' },
        scope: { type: 'string', enum: ['chapter', 'book'] },
        pages: { type: 'string', enum: ['single', 'spread'] },
        fit: { type: 'string', enum: ['width', 'height', 'none'] },
        zoom: { type: 'number' },
        fontScale: { type: 'number' },
        columns: { type: 'string', enum: ['single', 'multi'] },
        interaction: { type: 'string', enum: ['hand', 'orbit', 'select', 'magnify'] },
        folioView: { type: 'string', enum: ['reset', 'save'] },
        magnification: { type: ['number', 'null'] },
        toolbarPinned: { type: 'boolean' },
        printPreview: { type: 'boolean' },
        dieLines: { type: 'boolean' },
        finishes: { type: 'string', enum: ['flat', 'sheen', 'map'] },
        fitMarks: { type: 'string', enum: ['all', 'problems', 'none', 'book'] },
        guides: { type: 'object', description: '{ baselineGrid, frameBorders, looseLines, looseLineThreshold, characterGrid, pageNegative, marginBoxes }.' },
        settingsGroup: { type: 'string' },
        settingsSection: { type: 'string', description: 'Section id (discover via sandbox_get_config action="find").' },
        settingsHelp: { type: 'boolean' },
        settingsChangedOnly: { type: 'boolean' },
        configScope: SCOPE_LAYERS_PARAM,
        editingChapterStyle: { type: ['string', 'null'] },
        reflowShown: { type: 'boolean' },
        resource: { type: ['string', 'null'] },
        largeTargets: { type: 'boolean' },
        epubLayout: { type: 'string', enum: ['reflowable', 'fixed'] },
        scormLayout: { type: 'string', enum: ['fixed', 'reflowable'] },
        scormVersion: { type: 'string', enum: ['1.2', '2004'] },
        scormPick: { type: 'array', items: { type: 'string' } },
        jatsScope: { type: 'string', enum: ['chapter', 'book'] },
        jatsView: { type: 'string', enum: ['xml', 'rendered'] },
        goTo: {
          type: 'object',
          description: '{ step:"next"|"previous"|"first"|"last", chapter?, page?, position?, text?, anchor?, contents? }.',
          properties: {
            step: { type: 'string', enum: ['next', 'previous', 'first', 'last'] },
            chapter: CHAPTER_PARAM,
            page: { type: 'integer' },
            position: { type: 'integer', minimum: 1 },
            text: { type: 'string' },
            anchor: { type: 'string' },
            contents: { type: 'string' },
          },
          additionalProperties: false,
        },
      },
      additionalProperties: false,
    },
    execute: async (args, opts) => {
      const { goTo, ...viewArgs } = args;
      let viewResult: Record<string, unknown> | undefined;
      if (Object.keys(viewArgs).length > 0) {
        viewResult = (await invoke(h, 'sandbox_set_view', viewArgs, opts)) as Record<string, unknown>;
      }
      if (goTo && typeof goTo === 'object') {
        const navResult = (await invoke(h, 'sandbox_go_to_page', goTo as Record<string, unknown>, opts)) as Record<string, unknown>;
        return viewResult ? { ...viewResult, navigation: navResult } : navResult;
      }
      if (!viewResult) return invoke(h, 'sandbox_set_view', {}, opts);
      return viewResult;
    },
  };

  const runViewer: WebMcpTool = {
    name: 'sandbox_run_viewer',
    title: 'Run viewer toolbar action',
    description: 'Run a viewer toolbar command: regenerate (pdf/epub/scorm/jats), print, check (PDF print conformance), download (pdf/epub/scorm/jats), play_video, or stop_video.',
    inputSchema: {
      type: 'object',
      properties: {
        action: { type: 'string', enum: ['regenerate', 'print', 'check', 'download', 'play_video', 'stop_video'] },
        viewer: { type: 'string', enum: ['canvas', 'pdf', 'folio', 'html', 'epub', 'scorm', 'jats'] },
        resource: { type: 'string' },
        page: { type: 'integer' },
        x: { type: 'number' },
        y: { type: 'number' },
        wait: WAIT_PARAM,
      },
      required: ['action'],
      additionalProperties: false,
    },
    execute: (args, opts) => invoke(h, 'sandbox_run_viewer', args, opts),
  };

  return [editText, manageChapters, setConfig, manageDesign, editLayout, undo, setView, runViewer];
}
