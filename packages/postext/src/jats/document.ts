// The JATS writer (#1964): one journal article as JATS XML, from the
// chapters' Markdown read by the engine parser (the walk of the semantic
// Word writer), the `article` front matter, the book's resources, numbers
// and citations. Runs where the engine runs: no Node built-ins.

import { readArticle } from '../article/parse.js';
import { all, parseXml, text } from './checks/dom.js';
import type { ArticleMetadata } from '../article/types.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import type { ContentBlock } from '../parse/types.js';
import { resolveAllConfig } from '../pipeline/config.js';
import { resolvedCodeStyle } from '../defaults/text/codeStyle.js';
import { buildTree } from '../word/semantic/blocks.js';
import { parseChapter, type ParsedChapter } from '../word/semantic/chapter.js';
import { refList } from './back/references.js';
import { blockInline, Flow } from './body/flow.js';
import { writeParts, type ArticlePart } from './body/parts.js';
import { resourceXml } from './body/figures.js';
import { jatsChecks } from './checks/checks.js';
import { warner } from './context.js';
import { doctypeDeclaration } from './doctype.js';
import { frontXml } from './front/meta.js';
import { prepareJats } from './prepare.js';
import { prettyXml } from './pretty.js';
import type { JatsDocumentOptions, JatsResult, JatsWarning } from './types.js';
import { el, esc } from './xml.js';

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
  const parsed: ParsedChapter[] = options.chapters.map((c) => parseChapter(c, { fences: code.blocks, indentedCode: code.indentedCode, ...(book.bodyText.plusUnderline ? { plusUnderline: true } : {}), ...(book.typography ? { quotes: book.typography.quotes } : {}), ...(book.markdown?.mathml === false ? {} : { mathml: true }) }));

  // The article's metadata: its `article` front matter, else what the
  // plain keys (`title`, `author`) say.
  const metadata = (extractFrontmatter(options.chapters[0]?.markdown ?? '').metadata ?? {}) as Record<string, unknown>;
  const read = readArticle(metadata);
  for (const issue of read.issues) warn('articleMetadata', issue.message, issue.path);
  if (!read.article) warn('noArticleMetadata', 'The front matter has no `article` key: the JATS front is written from the title and author alone');
  const article: ArticleMetadata = read.article ?? readArticle({ ...metadata, article: {} }).article!;
  const lang = options.lang ?? article.lang ?? options.config.locale ?? 'en';

  // The article's title: its metadata's, or the first heading's when the
  // text opens with a level-1 heading (which is then not a section).
  const skip = new Set<ContentBlock>();
  const first = parsed[0]?.blocks.find((b) => b.type !== 'directive');
  let titleXml: string | undefined;
  if (first?.type === 'heading' && (first.level ?? 1) === 1 && (!article.title || plain(first) === article.title.trim())) skip.add(first);
  const ctx = await prepareJats({ options, parsed, resolved: book, settings, warnings, warn, article, lang, untargeted: skip });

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
    references: ctx.citations?.works().map((w) => w.item) ?? [], abstract,
  };
}
