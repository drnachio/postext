import type { MeasurementCache } from 'postext';
import type { Options } from './args';
import type { FontSet } from './fonts';
import type { Book } from './input';
import type { Reporter } from './log';

/** What the runs of a book's variants share (`--all-variants`, #1984):
 *  the book read once (this variant's version of it), its faces resolved
 *  once and the paragraphs measured so far. */
export interface Preloaded {
  book: Book;
  fonts?: FontSet;
  cache: MeasurementCache;
}

/** What a command runs with. */
export interface CommandContext {
  command: string;
  /** Positional arguments: the book, the files. */
  inputs: string[];
  opts: Options;
  reporter: Reporter;
  /** The book already read, when a run builds several variants. */
  preloaded?: Preloaded;
}
