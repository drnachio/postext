// `postext check --all-variants` (#1960): the condition warnings of every
// version a book declares, each tagged with its variant.

import { conditionWarnings, conditionWarningText, extractFrontmatter, resolveConditionsConfig } from 'postext';
import type { Book } from '../../input';
import type { Layout } from '../../layout';
import { sourceAt } from '../../layout';
import type { Reporter } from '../../log';

export function checkAllVariants(book: Book, layout: Layout, reporter: Reporter): void {
  const variants = Object.keys(book.config.conditions?.variants ?? {});
  if (variants.length === 0) {
    reporter.warn({ kind: 'condition', severity: 'info', message: '--all-variants: the book declares no variants (conditions.variants)' });
    return;
  }
  const report: Record<string, number> = {};
  for (const variant of variants) {
    const conditions = resolveConditionsConfig({ ...book.config.conditions, active: variant }, book.config.variables, book.config.locale);
    let count = 0;
    layout.chapters.forEach((chapter) => {
      const fm = extractFrontmatter(chapter.markdown);
      for (const w of conditionWarnings(fm.content, conditions, fm.contentOffset)) {
        if (w.problem === 'neverShown') continue;
        count++;
        reporter.warn({
          kind: `condition.${w.problem}`,
          severity: 'warning',
          message: `[${variant}] ${conditionWarningText(w)}`,
          at: sourceAt(chapter, w.sourceStart),
          data: { variant },
        });
      }
    });
    report[variant] = count;
  }
  reporter.data.variants = report;
}
