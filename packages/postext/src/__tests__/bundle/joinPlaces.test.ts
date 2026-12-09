import { describe, expect, it } from 'vitest';
import { choiceProblems, planPartJoin, proposeChoices, proposedPlace, replacedChapter, type JoinSide } from '../../bundle/index.js';
import type { PostextConfig } from '../../types.js';

// Chapters with no number placed by position, and new chapters put before the back matter.

const config: PostextConfig = {};
// Front matter with no headings, chapters 1 and 2, and a bibliography and an index with no number.
const book: JoinSide = {
  chapters: [
    { title: 'Portadilla', markdown: 'Reconocimiento de patrones\n' },
    { title: 'Créditos', markdown: '© Editorial\n' },
    { title: 'Uno', markdown: '# Uno\n' },
    { title: 'Dos', markdown: '# Dos\n' },
    { title: 'Bibliografía', markdown: 'Referencias.\n' },
    { title: 'Índice', markdown: 'Índice alfabético.\n' },
  ],
  resources: [],
  config,
};

describe('a new numbered chapter', () => {
  it('goes after the last numbered chapter, before the back matter', () => {
    const part: JoinSide = { chapters: [{ title: 'Tres', markdown: '# Tres {startAt=3}\n' }], resources: [], config };
    const choices = proposeChoices(book, part);
    expect(choices).toEqual([{ action: 'add', number: 3 }]);
    expect(planPartJoin(book, part, choices).steps).toMatchObject([{ kind: 'add', index: 4, number: 3 }]);
  });
});

describe('chapters with no number', () => {
  // A part counted on its own per file: a prologue that opens chapter 3, chapter 3, and new credits.
  const part: JoinSide = {
    chapters: [
      { title: 'Prólogo', markdown: 'Unas palabras.\n' },
      { title: 'Tres', markdown: '# Tres\n' },
      { title: 'créditos ', markdown: '© Otra editorial\n' },
    ],
    numbers: [null, 3, null],
    resources: [],
    config,
  };

  it('are left out unless asked to be placed', () => {
    expect(proposeChoices(book, part).map((c) => c.action)).toEqual(['skip', 'add', 'skip']);
  });

  it('take the place of the unnumbered chapter of the same title, or go where the part puts them', () => {
    const choices = proposeChoices(book, part, { placeUnnumbered: true });
    // The prologue opens chapter 3, which is added after chapter 2: it goes after Dos.
    expect(choices[0]).toMatchObject({ action: 'add', at: 3 });
    expect(choices[1]).toEqual({ action: 'add', number: 3 });
    expect(choices[2]).toMatchObject({ action: 'replace', at: 1 });
    expect(replacedChapter(book, choices[2]!)).toBe(1);
    expect(choiceProblems(book, part, choices)).toEqual([]);
    const plan = planPartJoin(book, part, choices);
    // Applied in order, the book reads: front matter, Uno, Dos, Prólogo, Tres, Bibliografía, Índice.
    // A replace names the book's chapter by its position before the join (the Sandbox, by its id).
    const rows = book.chapters.map((c, orig) => ({ orig, title: c.title }));
    for (const step of plan.steps) {
      if (step.kind === 'replace') rows.find((r) => r.orig === step.at)!.title = step.title;
      else rows.splice(step.index, 0, { orig: -1, title: step.title });
    }
    const titles = rows.map((r) => r.title);
    expect(titles).toEqual(['Portadilla', 'créditos ', 'Uno', 'Dos', 'Prólogo', 'Tres', 'Bibliografía', 'Índice']);
    // A heading only gets a number when its place does not give it.
    expect(plan.steps.find((s) => s.title === 'Tres')!.markdown).toBe('# Tres\n');
  });

  it('go where the part places them', () => {
    const loose: JoinSide = { chapters: [{ title: 'Dedicatoria', markdown: 'A mis padres.\n' }], places: [{ number: 0 }], resources: [], config };
    expect(proposeChoices(book, loose, { placeUnnumbered: true })).toEqual([{ action: 'add', number: 1, at: 1 }]);
    // With nothing to go by, at the end.
    expect(proposedPlace(book, null)).toBe(5);
    expect(proposedPlace(book, { number: 2 })).toBe(3);
    expect(proposedPlace(book, { number: 1, before: true })).toBe(1);
  });

  it('keep the order of the part when several go after one chapter', () => {
    const two: JoinSide = { chapters: [{ title: 'A', markdown: 'a\n' }, { title: 'B', markdown: 'b\n' }], resources: [], config };
    const plan = planPartJoin(book, two, [{ action: 'add', number: 1, at: -1 }, { action: 'add', number: 1, at: -1 }]);
    expect(plan.steps.map((s) => s.kind === 'add' && s.index)).toEqual([0, 1]);
  });

  it('keep the order of the part among the chapters it adds at the same spot', () => {
    const short: JoinSide = { chapters: [book.chapters[2]!, book.chapters[3]!, book.chapters[4]!], resources: [], config };
    const tail: JoinSide = {
      chapters: [{ title: 'Interludio', markdown: 'Pausa.\n' }, { title: 'Tres', markdown: '# Tres {startAt=3}\n' }, { title: 'Epílogo', markdown: 'Fin.\n' }, { title: 'Cuatro', markdown: '# Cuatro\n' }],
      resources: [],
      config,
    };
    const choices = proposeChoices(short, tail, { placeUnnumbered: true });
    // Interludio follows chapter 2 in the part, Epílogo chapter 3: both are placed after Dos, the book's last.
    expect(choices.map((c) => c.at)).toEqual([1, undefined, 1, undefined]);
    const plan = planPartJoin(short, tail, choices);
    const titles = short.chapters.map((c) => c.title);
    for (const step of plan.steps) if (step.kind === 'add') titles.splice(step.index, 0, step.title);
    expect(titles).toEqual(['Uno', 'Dos', 'Interludio', 'Tres', 'Epílogo', 'Cuatro', 'Bibliografía']);
    // A placed chapter counts as the numbered one before it: the number its file is named after.
    expect(plan.steps.map((s) => [s.title, s.number])).toEqual([['Tres', 3], ['Cuatro', 4], ['Interludio', 2], ['Epílogo', 3]]);
  });

  it('cannot replace a numbered chapter, a chapter twice, or a place the book lacks', () => {
    const two: JoinSide = { chapters: [{ title: 'A', markdown: 'a\n' }, { title: 'B', markdown: 'b\n' }], resources: [], config };
    expect(choiceProblems(book, two, [{ action: 'replace', number: 1, at: 2 }, { action: 'skip', number: 1 }])).toEqual([{ chapter: 0, problem: 'unnumbered' }]);
    expect(choiceProblems(book, two, [{ action: 'replace', number: 1, at: 0 }, { action: 'replace', number: 1, at: 0 }])).toEqual([{ chapter: 1, problem: 'samePlace' }]);
    expect(choiceProblems(book, two, [{ action: 'add', number: 1, at: 6 }, { action: 'add', number: 1, at: -1 }])).toEqual([{ chapter: 0, problem: 'noSuchChapter' }]);
  });
});
