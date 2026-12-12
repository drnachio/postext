// The JATS writer (#1964): one journal article as JATS XML, from the
// chapters' Markdown read by the engine parser (the walk of the semantic
// Word writer), the `article` front matter, the book's resources, numbers
// and citations. Runs where the engine runs: no Node built-ins.

import { readArticle } from '../article/parse.js';
import { all, parseXml, text } from './checks/dom.js';
import type { ArticleMetadata } from '../article/types.js';
import { initMathEngine } from '../math/engine.js';
import { texLabels } from '../parse/equationLabels.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import type { ContentBlock } from '../parse/types.js';
import { resolveAllConfig } from '../pipeline/config.js';
import { computeHeadingContext } from '../pipeline/resources/resourceNumbering.js';
import { headingIsNumbered } from '../pipeline/sections/headingStyles.js';
import { numberStatements, type CountedTarget, type StatementCounterState } from '../pipeline/text/statementNumbering.js';
import { resolvedCodeStyle } from '../defaults/text/codeStyle.js';
import { numberingConfigOf } from '../defaults/resources/numberingScope.js';
import type { HeadingCounters } from '../types.js';
import { buildTree } from '../word/semantic/blocks.js';
import { parseChapter, type ParsedChapter } from '../word/semantic/chapter.js';
import { bookNumbers } from '../word/semantic/engineNumbers.js';
import { prepareJatsCitations } from './back/citations.js';
import { refList } from './back/references.js';
import { prepareFigureFiles } from './body/assets.js';
import { blockInline, Flow } from './body/flow.js';
import { writeParts, type ArticlePart } from './body/parts.js';
import { resourceXml } from './body/figures.js';
import { resourceOf } from './body/refs.js';
import { jatsChecks } from './checks/checks.js';
import { resourceXmlId, warner, type HeadingTarget, type JatsContext } from './context.js';
import { doctypeDeclaration } from './doctype.js';
import { frontXml } from './front/meta.js';
import { prettyXml } from './pretty.js';
import type { JatsDocumentOptions, JatsResult, JatsWarning } from './types.js';
import { el, esc, IdRegistry } from './xml.js';

/** The text of each `<p>` of an abstract written as JATS, read with the
 *  checks' XML reader (no tag stripping by pattern). */
function abstractParagraphs(xml: string): string[] {
  if (!xml) return [];
  try {
    const top = parseXml(`<abstract>${xml}</abstract>`);
    return all(top, 'p').map((p) => text(p).trim()).filter(Boolean);
  } catch {
    return [];
  }
}
const plain = (b: ContentBlock): string => b.text.replace(/[\u2028\uFFFC]/g, ' ').replace(/\s+/g, ' ').trim();

/** Write the article as JATS XML, with the figures' files it names. */
export async function jatsDocument(options: JatsDocumentOptions): Promise<JatsResult> {
  const s = options.jats ?? {};
  const settings: JatsResult['settings'] = {
    tagSet: s.tagSet ?? 'publishing', version: s.version ?? '1.4', profile: s.profile ?? 'none',
    math: s.math ?? 'mathml+tex', references: s.references ?? 'both', figureFormat: s.figureFormat ?? 'original',
    assetDir: s.assetDir ?? '',
  };
  const warnings: JatsWarning[] = [];
  const warn = warner(warnings);
  const book = resolveAllConfig(options.config);
  const code = resolvedCodeStyle(book);
  const parsed: ParsedChapter[] = options.chapters.map((c) => parseChapter(c, { fences: code.blocks, indentedCode: code.indentedCode, ...(book.bodyText.plusUnderline ? { plusUnderline: true } : {}), ...(book.typography ? { quotes: book.typography.quotes } : {}) }));
  const resources = options.resources ?? [];

  // The article's metadata: its `article` front matter, else what the
  // plain keys (`title`, `author`) say.
  const metadata = (extractFrontmatter(options.chapters[0]?.markdown ?? '').metadata ?? {}) as Record<string, unknown>;
  const read = readArticle(metadata);
  for (const issue of read.issues) warn('articleMetadata', issue.message, issue.path);
  if (!read.article) warn('noArticleMetadata', 'The front matter has no `article` key: the JATS front is written from the title and author alone');
  const article: ArticleMetadata = read.article ?? readArticle({ ...metadata, article: {} }).article!;
  const lang = options.lang ?? article.lang ?? options.config.locale ?? 'en';

  const ids = new IdRegistry();
  // An article numbers its figures and tables through the document
  // (#2007): the labels print what the layout prints.
  const config = numberingConfigOf(options.config, '', metadata);
  const numbers = bookNumbers(parsed, config, book, resources);
  // Numbered formulas, chapter after chapter.
  const targets = new Map<string, CountedTarget>();
  let counters: StatementCounterState | undefined;
  let headingsAt: HeadingCounters | undefined;
  for (const pc of parsed) {
    const n = numberStatements(pc.blocks, book, { ...(headingsAt ? { headings: headingsAt } : {}), ...(counters ? { counters } : {}) });
    for (const [id, t] of n.targets) if (!targets.has(id)) targets.set(id, t);
    counters = n.counters;
    const ctxs = computeHeadingContext(pc.blocks, headingsAt, (b) => headingIsNumbered(b, book));
    if (ctxs.length) headingsAt = ctxs[ctxs.length - 1];
  }

  // The article's title: its metadata's, or the first heading's when the
  // text opens with a level-1 heading (which is then not a section).
  const skip = new Set<ContentBlock>();
  const first = parsed[0]?.blocks.find((b) => b.type !== 'directive');
  let titleXml: string | undefined;
  if (first?.type === 'heading' && (first.level ?? 1) === 1 && (!article.title || plain(first) === article.title.trim())) skip.add(first);

  // What references point to: sections, formulas, anchors, notes.
  const sections = new Map<ContentBlock, HeadingTarget>();
  const headings = new Map<string, HeadingTarget>();
  const formulas = new Map<string, string>();
  const anchors = new Map<string, string>();
  const noteDefs: Map<string, ContentBlock>[] = [];
  const blockResources = new Set<string>();
  const cited = new Set<string>();
  let secCount = 0;
  parsed.forEach((pc, ci) => {
    const defs = new Map<string, ContentBlock>();
    noteDefs.push(defs);
    pc.blocks.forEach((b, bi) => {
      if (b.type === 'heading' && !skip.has(b)) {
        const own = b.attrs?.id;
        const number = numbers.headings[ci]?.[bi]?.trim().replace(/[.:]$/, '') || undefined;
        const t: HeadingTarget = { xmlId: ids.fresh(own ?? `sec${++secCount}`), title: plain(b), ...(number ? { number } : {}) };
        sections.set(b, t);
        if (own && !headings.has(own)) headings.set(own, t);
      }
      if (b.type === 'mathDisplay' && b.tex) {
        const labels = texLabels(b.tex).filter((l) => targets.has(l));
        if (labels.length) {
          const id = ids.fresh(labels[0]!);
          for (const l of labels) if (!formulas.has(l)) formulas.set(l, id);
        }
      }
      for (const m of b.anchorMarks ?? []) if (!anchors.has(m.anchorId) && !headings.has(m.anchorId)) anchors.set(m.anchorId, ids.fresh(m.anchorId));
      if (b.footnoteDef !== undefined && !defs.has(b.footnoteDef)) defs.set(b.footnoteDef, b);
      if (b.type === 'resourceBlock' && b.resourceId) { blockResources.add(b.resourceId); cited.add(b.resourceId); }
      for (const sp of b.spans) if (sp.ref) cited.add(sp.ref.resourceId);
    });
  });

  const citations = await prepareJatsCitations(parsed, book, resources, ids);
  const needsMath = settings.math !== 'tex' && (options.chapters.some((c) => c.markdown.includes('$')) || resources.some((r) => r.caption?.includes('$') || r.table?.model.rows.some((row) => row.some((cell) => cell.content.includes('$')))));
  if (needsMath) {
    try {
      await initMathEngine();
    } catch (e) {
      warn('mathUnavailable', `Formulas are written as TeX only: ${(e as Error).message}`);
    }
  }
  const resourceMap = new Map(resources.map((r) => [r.id, r]));
  const ctx: JatsContext = {
    settings, config, resolved: book, lang, article, ids, warn, warnings,
    resources: resourceMap, numbers, targets, sections, headings, anchors, formulas,
    notes: [], noteDefs, ...(citations ? { citations } : {}),
    files: { get: () => undefined, all: () => [] },
    placed: new Map(), referenced: new Set(), blockResources, chapter: 0, mathCount: 0,
  };
  const pictureIds = [...cited].map((id) => resourceOf(ctx, id)?.id).filter((id): id is string => !!id);
  ctx.files = await prepareFigureFiles({
    resources: resourceMap, ids: pictureIds, xmlId: (id) => resourceXmlId(ctx, id), format: settings.figureFormat,
    assetDir: settings.assetDir, bytes: options.resourceBytes, rasterize: options.rasterize, warn,
  });

  // The body, the article's parts collected on the way.
  const parts: ArticlePart[] = [];
  const body = new Flow(ctx, { parts: (name, node) => parts.push({ name, node }), skip });
  parsed.forEach((pc, ci) => {
    ctx.chapter = ci;
    if (ci === 0 && first && skip.has(first)) titleXml = blockInline(ctx, first);
    body.nodes(buildTree(pc.blocks));
  });
  ctx.chapter = 0;
  const written = writeParts(ctx, parts);
  // Resources cited from where they cannot stand (a note, an abstract) go
  // at the end of the body.
  for (const id of ctx.referenced) if (!ctx.placed.has(id)) body.append(resourceXml(ctx, id));
  const authoring = settings.tagSet === 'authoring';
  if (authoring) body.appendSections(written.sections);
  const bodyXml = body.finish();

  const front = frontXml(ctx, article, {
    ...(written.abstract !== undefined ? { abstract: written.abstract } : {}),
    transAbstracts: written.transAbstracts,
    notes: authoring ? [] : written.notes,
    ...(titleXml ? { title: titleXml } : {}),
  });
  const notes = authoring ? [] : ctx.notes.map((n) => el('fn', { id: n.xmlId }, el('label', undefined, esc(n.label)) + el('p', undefined, n.xml ?? '')));
  const back = written.back + (authoring ? '' : written.sections) + (notes.length ? el('fn-group', undefined, notes.join('')) : '') + refList(ctx);
  const root = el('article', {
    'article-type': article.type, 'dtd-version': settings.version, 'xml:lang': lang,
    'xmlns:mml': 'http://www.w3.org/1998/Math/MathML', 'xmlns:xlink': 'http://www.w3.org/1999/xlink', 'xmlns:ali': 'http://www.niso.org/schemas/ali/1.0/',
  }, front + (bodyXml ? el('body', undefined, bodyXml) : '') + (back ? el('back', undefined, back) : ''));
  const xml = `<?xml version="1.0" encoding="UTF-8"?>\n${doctypeDeclaration(settings.tagSet, settings.version)}\n${prettyXml(root)}\n`;
  for (const w of jatsChecks(xml, settings.profile)) warn(w.code, w.message, w.path);
  const abstractXml = written.abstract ?? (article.abstract ? `<p>${esc(article.abstract)}</p>` : '');
  const abstract = abstractParagraphs(abstractXml);
  return {
    xml, assets: ctx.files.all().filter((a) => ctx.placed.has(a.resourceId)), warnings, settings, article,
    references: citations?.works().map((w) => w.item) ?? [], abstract,
  };
}
