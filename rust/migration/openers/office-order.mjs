// Run on the JSON lines written by office_boxes.py --prepare.
import { readFileSync } from 'node:fs';
import { orderProblems } from '../../../packages/postext/src/word/semantic/inspect.ts';

const parts = readFileSync(0, 'utf8').trim().split('\n');
for (const part of parts) {
  const [book, file, xml] = JSON.parse(part);
  for (const problem of orderProblems(xml)) {
    throw new Error(`${book}/${file} ${problem}`);
  }
}
console.log(parts.length, 'XML parts checked for property order');
