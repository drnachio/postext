// What the content documents need from the rest of the book.

import { relativeHref } from '../href.js';
import type { FileModel } from '../model.js';
import type { BookModel, Loc } from '../walk.js';

/** What a content document needs from the rest of the book. */
export interface SerializeContext {
  book: BookModel;
  /** The book's title (`<title>` of a document without heading). */
  bookTitle: string;
  /** Href of a picture relative to the package document (`tint`: its copy
   *  painted in that colour), or undefined. */
  imageHref(fileId: string, tint?: string): string | undefined;
  /** The href of a self-hosted video's file (#454), when the book carries it. */
  videoHref?(fileId: string): string | undefined;
  /** Href of the stylesheet relative to the package document. */
  stylesheet: string;
  /** Accessible name of a note's link back to its marker. */
  backLabel(lang: string): string;
  /** What a reader's answers to the exercises are kept under (#1231):
   *  the book's. Default: each document's path. */
  exerciseKey?: string;
}

export function locHref(loc: Loc, from: FileModel): string {
  return loc.file === from ? `#${loc.id}` : `${relativeHref(from.href, loc.file.href)}#${loc.id}`;
}
