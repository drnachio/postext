// The Checks panel's JATS group (#2006): the warnings of the article the
// book is (its whole text, as Export JATS… writes it), each at the line
// of the Markdown or of the front matter it comes from. The article
// metadata problems are left out: the engine lists them already.

import type { JatsWarningCode } from 'postext/jats';
import { jatsWarningGroup } from '../../export/jats/jatsOptions.js';
import type { Warning } from '../../warnings/types.js';
import type { JatsBuilt } from './jatsBuild.js';
import type { JatsChapter } from './jatsInputs.js';

export function jatsCheckWarnings(built: JatsBuilt | null, chapters: readonly JatsChapter[]): Warning[] {
  if (!built) return [];
  const out: Warning[] = [];
  built.warnings.forEach((w, i) => {
    if (w.code === 'articleMetadata') return;
    const t = built.targets[i];
    const chapterIndex = t ? chapters.findIndex((c) => c.id === t.chapterId) : -1;
    const at: Partial<Warning> = t && chapterIndex >= 0
      ? { sourceStart: t.start, sourceEnd: t.end, line: t.line, chapterId: t.chapterId, chapterIndex, chapterLine: t.line, chapterStart: t.start, chapterEnd: t.end }
      : {};
    out.push({
      id: `jats-${i}-${w.code}-${w.path ?? ''}`,
      payload: { kind: 'jatsCheck', code: w.code, group: jatsWarningGroup(w.code as JatsWarningCode), message: w.message, path: w.path ?? '' },
      ...at,
    });
  });
  return out;
}
