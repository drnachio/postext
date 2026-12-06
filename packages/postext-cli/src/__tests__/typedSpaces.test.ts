import { describe, expect, it } from 'bun:test';
import { runningLines, spaced } from '../../scripts/typedSpaces';

// The spaces the whole-book editing check types (`scripts/check-editing.ts`).

const LISTING = [
  'A longer piece of code is a listing.',
  '',
  '```js {title="chapter.js"}',
  'import { buildDocument } from \'postext\';',
  'import { renderToPdf } from \'postext-pdf\';',
  '',
  'const doc = buildDocument(markdown, config);',
  '```',
  '',
  'A line wider than its column turns over.',
].join('\n');

describe('the space typed after every paragraph (--spaces)', () => {
  it('is typed after a paragraph, not at the end of a line of a listing (#1835)', () => {
    const typed = spaced(LISTING).split('\n');
    const written = LISTING.split('\n');
    expect(typed.flatMap((line, i) => (line === written[i] ? [] : [i]))).toEqual([0, 9]);
    expect(typed[0]).toBe(`${written[0]} `);
    expect(typed[9]).toBe(`${written[9]} `);
  });

  it('leaves a display formula between its marks, and takes up after it', () => {
    const text = 'One.\n\n$$\nx\n\ny\n$$\n\nTwo.\n\n$$ z $$\n\nThree.';
    expect(runningLines(text.split('\n'))).toEqual([true, true, false, false, false, false, false, true, true, true, false, true, true]);
    expect(spaced(text)).toBe('One. \n\n$$\nx\n\ny\n$$\n\nTwo. \n\n$$ z $$\n\nThree. ');
  });
});
