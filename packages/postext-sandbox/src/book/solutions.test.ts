import { describe, expect, it } from 'vitest';
import { newChapter } from './chapterOps.js';
import { createBookPlanner } from './pagination.js';

const answers = '# Answers\n\n:::solutions{scope="book"}';
const question = (answer: string) => `:::exercise{#ex-1}
Choose the nearest planet.

- [ ] Venus
- [x] Mercury
- [ ] Mars

:::solution
${answer}
:::
:::`;

describe('a book-wide answer key in another chapter', () => {
  for (const extra of ['', 'See :ref{id=ex-1}.', ':::toc{of="figure"}', ':::index', ':::toc']) {
    it(`keeps exercises in book order and updates the key with ${extra || 'no other directive'}`, () => {
      const planner = createBookPlanner();
      const plan = (answer: string) => planner.plan([
        newChapter('one', 'Planets', question(answer), 1),
        newChapter('two', 'Sea', ':::exercise\nThe [[sea]] is blue.\n:::', 1),
        newChapter('key', 'Answers', `${answers}\n\n${extra}`, 1),
        newChapter('index', 'Index', ':::index', 1),
      ], {}, [], {}).byId;
      const before = plan('It is Mercury.');
      const after = plan('Mercury is closest to the Sun.');
      const exercises = after.key!.outline!.filter(e => e.kind === 'exercise');
      expect(exercises).toHaveLength(2);
      expect(JSON.stringify(exercises[0])).toContain('Mercury is closest');
      expect(JSON.stringify(exercises[1])).toContain('sea');
      expect(after.key!.outlineKey).not.toBe(before.key!.outlineKey);
      expect(after.index!.outlineKey).toBe(before.index!.outlineKey);
      expect(after.index!.outline?.some(e => e.kind === 'exercise')).toBe(false);
    });
  }
});
