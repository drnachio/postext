// The glossary's layout warning (#1989), as the engine raises it.

/** A glossary definition the margin had no room for (`glossary.margin`):
 *  why (`reason`), and whether it was set as a footnote of the use or left
 *  out. `id` is the entry's; `page` the book page of the use. */
export type GlossaryMarginPayload = {
  kind: 'glossaryMarginUnplaced';
  id: string;
  reason: 'narrow' | 'long' | 'full' | 'vertical';
  handling: 'footnote' | 'dropped';
  page?: number;
};
