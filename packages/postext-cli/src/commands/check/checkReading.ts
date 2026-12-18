// What `postext check` reads beyond the pages (#2414): cross-references
// whose words name another number or kind of target than the one they
// link to, and the reading order of the reflowable EPUB (a box or a figure
// read in the middle of a sentence, headings that skip a level).

import { bookCrossRefTargets, crossRefLabelIssues, type LayoutContinuation } from 'postext';
import { epubReadingOrderIssues, type EpubReadingOrderIssue } from 'postext-epub';
import type { Book } from '../../input';
import { sourceAt, type Layout } from '../../layout';
import type { Reporter } from '../../log';

/** Cross-references whose words disagree with their target, numbered over
 *  the whole book whatever chapters were laid out. */
export function checkCrossRefLabels(book: Book, layout: Layout, reporter: Reporter): void {
  const issues = reporter.time('crossRefs', () => {
    const start = book.start as LayoutContinuation | undefined;
    const targets = bookCrossRefTargets(book.chapters, book.config, book.resources, start);
    return crossRefLabelIssues(layout.chapters, targets);
  });
  for (const issue of issues) {
    reporter.warn({
      kind: `crossRef.${issue.kind}`,
      severity: 'warning',
      message: issue.kind === 'numberMismatch'
        ? `“${issue.written}” links to #${issue.id}, which the book numbers ${issue.expected}`
        : `“${issue.written}” links to #${issue.id}, which is ${issue.expected}`,
      at: sourceAt(layout.chapters[issue.chapter], issue.sourceStart),
      data: { id: issue.id, written: issue.written, expected: issue.expected },
    });
  }
  reporter.data.crossRefs = { issues: issues.length };
}

const INTERRUPTIONS: Record<Extract<EpubReadingOrderIssue, { kind: 'interruptedParagraph' }>['interruption'], string> = {
  box: 'a box',
  figure: 'a figure',
  table: 'a table',
  marginNote: 'a margin note',
};

function readingOrderMessage(issue: EpubReadingOrderIssue): string {
  if (issue.kind === 'headingSkip') {
    return `heading “${issue.text}” (level ${issue.to}) follows a level-${issue.from} heading: a reflowable EPUB writes it as a level-${issue.from + 1} heading; give it level ${issue.from + 1} or add the level it skips`;
  }
  return `${INTERRUPTIONS[issue.interruption]} is read in the middle of a sentence in a reflowable EPUB (“${issue.before}” | “${issue.after}”): move it after the paragraph, or join the two parts`;
}

/** The reflowable EPUB's reading order of the chapters laid out. */
export function checkReadingOrder(layout: Layout, reporter: Reporter): void {
  const issues = reporter.time('readingOrder', () => epubReadingOrderIssues(layout.docs));
  for (const issue of issues) {
    const chapter = layout.chapters[issue.doc];
    const { kind, doc: _doc, sourceStart, ...data } = issue;
    reporter.warn({
      kind: `readingOrder.${kind}`,
      severity: 'warning',
      message: readingOrderMessage(issue),
      at: sourceAt(chapter, sourceStart),
      data,
    });
  }
  reporter.data.readingOrder = { issues: issues.length };
}
