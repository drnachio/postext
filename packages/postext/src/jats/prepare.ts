// What the JATS and BITS writers read before writing (#1964, #2005): the
// book's numbers, the targets references point to (sections, formulas,
// anchors, notes), the citations, the maths engine and the figures' files,
// gathered in the writer's context.

import type { ArticleMetadata } from '../article/types.js';
import { initMathEngine } from '../math/engine.js';
import { hasMathMLInput } from '../math/mathmlInput/pass.js';
import { texLabels } from '../parse/equationLabels.js';
import { extractFrontmatter } from '../parse/frontmatter.js';
import type { ContentBlock } from '../parse/types.js';
import { computeHeadingContext } from '../pipeline/resources/resourceNumbering.js';
import { headingIsNumbered } from '../pipeline/sections/headingStyles.js';
import { numberStatements, type CountedTarget, type StatementCounterState } from '../pipeline/text/statementNumbering.js';
import { numberingConfigOf } from '../defaults/resources/numberingScope.js';
import type { HeadingCounters } from '../types.js';
import type { ResolvedConfig } from '../vdt.js';
import type { ParsedChapter } from '../word/semantic/chapter.js';
import { bookNumbers } from '../word/semantic/engineNumbers.js';
import { prepareJatsCitations } from './back/citations.js';
import { prepareFigureFiles } from './body/assets.js';
import { resourceOf } from './body/refs.js';
import { resourceXmlId, type HeadingTarget, type JatsContext } from './context.js';
import type { JatsDocumentOptions, JatsResult, JatsWarning } from './types.js';
import { IdRegistry } from './xml.js';

const plain = (b: ContentBlock): string => b.text.replace(/[\u2028\uFFFC]/g, ' ').replace(/\s+/g, ' ').trim();

export interface PrepareInput {
  options: JatsDocumentOptions;
  parsed: readonly ParsedChapter[];
  resolved: ResolvedConfig;
  settings: JatsResult['settings'];
  warnings: JatsWarning[];
  warn: JatsContext['warn'];
  article: ArticleMetadata | null;
  lang: string;
  /** Headings that are no section and no target (an article's title). */
  untargeted?: ReadonlySet<ContentBlock>;
}

/** The writer's context for the parsed chapters. */
export async function prepareJats(input: PrepareInput): Promise<JatsContext> {
  const { options, parsed, resolved: book, settings, warnings, warn, article, lang } = input;
  const resources = options.resources ?? [];
  const metadata = (extractFrontmatter(options.chapters[0]?.markdown ?? '').metadata ?? {}) as Record<string, unknown>;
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
      if (b.type === 'heading' && !input.untargeted?.has(b)) {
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
  const needsMath = settings.math !== 'tex' && (options.chapters.some((c) => c.markdown.includes('$') || hasMathMLInput(c.markdown)) || resources.some((r) => r.caption?.includes('$') || r.table?.model.rows.some((row) => row.some((cell) => cell.content.includes('$')))));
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
  return ctx;
}
