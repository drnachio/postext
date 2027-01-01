import type { PostextConfig, Resource } from '../../../types.js';
import type { ExportMap } from '../../anchors/types.js';
import type { BookStart } from '../../semantic/context.js';
import type { WordChapterInput } from '../../semantic/types.js';
import type { DocxImportNote } from '../types.js';
import type { SelfRead } from './selfRead.js';

/** The book a file is imported into, as the writer takes it: every
 *  chapter, the settings, the resources and their files. */
export interface DocxBook {
  chapters: WordChapterInput[];
  config: PostextConfig;
  resources?: Resource[];
  resourceBytes?: (fileId: string) => Uint8Array | undefined;
  rasterizeSvg?: (svg: string, widthPx: number, heightPx: number) => Promise<Uint8Array | undefined>;
  /** Where the book starts when it continues a longer one. */
  start?: BookStart;
}

/** A map written again from the book, and what goes with it. */
export interface RebuiltMap extends SelfRead {
  map: ExportMap;
  /** Fragments of the map the file holds no text for, because the book
   *  changed since the export: they are left alone. */
  unplaced: Set<string>;
  /** Bookmarks of the file whose text the book no longer has. */
  foreign: Set<string>;
  /** Fragments matched by their place alone: the file lacks their names
   *  where they stand (`nameLost`). Their text is read where unmarked
   *  text stands in their place (`lost.ts`); else they are left alone. */
  lost: Set<string>;
  notes: DocxImportNote[];
}
