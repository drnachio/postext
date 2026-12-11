// What the parser records of a construct of GitHub-flavoured Markdown it
// converted (#1950).
import type { Resource } from '../../types/resources/resources.js';

/** A pipe table read as a table resource. */
export interface GfmTableInfo {
  construct: 'table';
  /** The resource the table becomes: a `kind: 'table'` resource, in the
   *  built-in `unnumbered` type set where the table stands when it has no
   *  caption line, else a numbered `table` that floats as tables do. */
  resource: Resource;
}

/** An image alone on its line (`![alt](src "title")`), read as a picture
 *  resource made from the resource whose file `src` names. */
export interface GfmImageInfo {
  construct: 'image';
  /** The id the picture's resource takes (its `{#id}`, else one made from
   *  the line). */
  id: string;
  /** The address as written (`resources/map.png`, `./map.svg`). */
  src: string;
  alt: string;
  /** The title (`"…"` after the address): the caption, which numbers the
   *  picture as a figure. */
  title?: string;
  /** The link of a linked image (`[![alt](src)](href)`). */
  href?: string;
}

/** A thematic break (`---`, `***`, `___`). */
export interface GfmBreakInfo {
  construct: 'break';
}

export type GfmBlockInfo = GfmTableInfo | GfmImageInfo | GfmBreakInfo;

/** A link reference definition (`[id]: url "title"`): where its label
 *  points. */
export interface LinkDefinition {
  url: string;
  title?: string;
}
