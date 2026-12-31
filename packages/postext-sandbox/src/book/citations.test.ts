import { describe, expect, it } from 'vitest';
import { newChapter } from './chapterOps.js';
import { continuationAfter, type PostextConfig, type VDTDocument } from 'postext';
import { layoutCacheKey } from './layoutKeys.js';
import { layOutBookChain } from './chain.js';
import { chapterLayoutFromDoc, createBookPlanner, sameChapterLayout, sameLayoutInputs } from './pagination.js';

const first = newChapter('first', 'Bees', `---
references:
  - id: smith
    type: book
    title: The Bees
---

See [@smith].`, 1);

describe('book citation context', () => {
  it('finds a bibliography in a chapter without citations and notices if it moves', () => {
    const planner = createBookPlanner();
    const plan = (where: string) => {
      const chapter = (id: string) => newChapter(id, id, `# ${id}\n\n${where === id ? ':::bibliography' : 'Text.'}`, 1);
      return planner.plan([first, chapter('works'), chapter('end')], {}, [], {}).byId;
    };
    const automatic = plan('');
    expect(automatic.end!.citations).toMatchObject({ placed: false, last: true });
    for (const where of ['works', 'end']) {
      const current = plan(where);
      expect(current.first!.citations?.placed).toBe(true);
      expect(current.end!.citations).toMatchObject({ placed: true, last: true });
      expect(current.end!.outlineKey).not.toBe(automatic.end!.outlineKey);
    }
    expect(plan('').end!.citations?.placed).toBe(false);
  });
});

const doc = (extra: number) => ({
  pages: [{ index: 0, pageNumberValue: 1, pageNumberFormat: 'decimal' }],
  blocks: [{ pageIndex: 0 }],
  ...(extra ? { citationFootnotes: extra } : {}),
}) as unknown as VDTDocument;

describe('document notes alongside citations', () => {
  const config: PostextConfig = { footnotes: { numbering: 'document' }, citations: { style: 'chicago-notes-bibliography' } };
  const chapters = [
    { ...first, markdown: first.markdown + '\n\nAlso [@smith] and a note[^n].\n\n[^n]: Read [@smith].' },
    newChapter('middle', 'Plain', 'A chapter without citations.', 1),
    newChapter('end', 'Later', 'A note[^z].\n\n[^z]: Last.', 1),
  ];
  const start = { footnoteNumber: 8 };

  it('can include generated calls in the public counter API', () => {
    const source = chapters[0]!;
    expect(continuationAfter(source, config, start).footnoteNumber).toBe(9);
    expect(continuationAfter(source, config, start, doc(2)).footnoteNumber).toBe(11);
  });

  it('invalidates later layouts even when changing a note count leaves page counts alone', () => {
    const planner = createBookPlanner();
    const provisional = planner.plan(chapters, config, [], {}, start);
    const record = (n: number) => chapterLayoutFromDoc(doc(n), provisional.byId.first!,
      { markdown: chapters[0]!.markdown, config, resources: [] })!;
    const after = (n: number) => planner.plan(chapters, config, [], { first: record(n) }, start);
    expect(after(2).byId.middle!.continuation?.footnoteNumber).toBe(11);
    expect(after(2).byId.end!.continuation?.footnoteNumber).toBe(11);
    expect(after(1).byId.end!.continuation?.footnoteNumber).toBe(10);
    expect(sameChapterLayout(record(1), record(2))).toBe(false);
    expect(sameLayoutInputs(after(1).byId.middle!, after(2).byId.middle!)).toBe(false);
    expect(after(1).byId.end!.continuationKey).not.toBe(after(2).byId.end!.continuationKey);
  });

  it('keys the worker cache by the actual note count even with the same plan', () => {
    const key = (n: number) => layoutCacheKey({
      markdown: 'A note[^z].', metadata: {}, config, resources: [],
      continuation: { footnoteNumber: n }, continuationKey: 'same', outlineKey: '',
    });
    expect(key(9)).not.toBe(key(11));
  });

  it('replaces provisional counts on each print pass without counting the start twice', async () => {
    const planner = createBookPlanner();
    const firstPlan = planner.plan(chapters, config, [], {}, start).byId.first!;
    const layout = chapterLayoutFromDoc(doc(2), firstPlan, { markdown: chapters[0]!.markdown, config, resources: [] })!;
    for (const prior of [false, true]) {
      const plan = planner.plan(chapters, config, [], prior ? { first: layout } : {}, start);
      for (const actual of [0, 1, 2]) {
        const seen: (number | undefined)[] = [];
        await layOutBookChain(chapters.map(c => plan.byId[c.id]!), async (part, inherited) => {
          seen.push(inherited?.footnoteNumber);
          return doc(part.index ? 0 : actual);
        }, false);
        expect(seen).toEqual([8, 9 + actual, 9 + actual]);
      }
    }
  });
});
