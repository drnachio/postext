import type { AnnotationKind } from 'postext/annotate';
import type { ViewerLabels, ViewerOptions } from './types.js';

export const DEFAULT_LABELS: ViewerLabels = {
  viewer: 'Document pages',
  page: 'Page {n} of {count}',
  selection: '{count} characters selected',
  selectionCleared: 'Selection cleared',
  annotation: '{kind}: {text}',
  caretLine: '{text}',
  kinds: {
    highlight: 'Highlight',
    underline: 'Underline',
    strike: 'Deletion',
    replace: 'Replacement',
    insert: 'Insertion',
    note: 'Note',
    box: 'Box',
  } satisfies Record<AnnotationKind, string>,
};

export function labelsOf(given: ViewerOptions['labels']): ViewerLabels {
  return { ...DEFAULT_LABELS, ...given, kinds: { ...DEFAULT_LABELS.kinds, ...given?.kinds } };
}

/** A label with its `{name}` slots filled. */
export function fill(template: string, values: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (all, name: string) => (name in values ? String(values[name]) : all));
}
