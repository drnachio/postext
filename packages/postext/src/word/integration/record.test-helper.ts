// Optional cross-engine replay for #2451. Keep the actual compressed
// bytes from both writers, including complete packages after a Word
// operation. A new empty directory is used for each recording.
import type { DocxEditResult } from '../roundtrip/types.js';
import type { WordChapterInput } from '../semantic/types.js';
// @ts-expect-error -- Node only, the package compiles without @types/node.
import { writeFileSync } from 'node:fs';

interface Operation {
  chapter: number;
  at: number;
  word: string;
  by: string;
  edits: DocxEditResult['edits'];
}

let sequence = 0;

export function recordWordBook(dir: string, variant: string, name: string, chapters: WordChapterInput[], bytes: Uint8Array) {
  const stem = dir + '/' + variant + '-' + String(++sequence).padStart(6, '0');
  const write = (suffix: string, data: Uint8Array | string): void => writeFileSync(stem + suffix, data, { flag: 'wx' });
  write('.docx', bytes);
  const changes: Operation[] = [];
  return {
    add(chapter: number, edit: Pick<Operation, 'at' | 'word' | 'by'>, copy: Uint8Array, result: DocxEditResult) {
      changes.push({ chapter, at: edit.at, word: edit.word, by: edit.by, edits: result.edits });
      write('-' + String(changes.length) + '.docx', copy);
    },
    finish() {
      write('.json', JSON.stringify({ variant, name, chapters, changes }) + '\n');
    },
  };
}
