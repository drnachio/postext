// The braille writer (#1977): the codes' cells, grade 2's whole-word
// contractions, the pages of a chapter (line widths, page breaks, page
// numbers), formulas in Nemeth from the speech engine, BRF and PEF.
import { describe, expect, it } from 'vitest';
import {
  asciiBraille,
  BRAILLE_TABLES,
  brailleAscii,
  brailleToPef,
  renderToBrf,
  renderToPef,
  resolveBrailleConfig,
  translatePieces,
  translateText,
  wrapCells,
} from '../../braille/index.js';
import { stripBrailleDefaults } from '../../defaults/output/braille.js';
import { stripConfigDefaults } from '../../defaults/index.js';
import { initMathEngine } from '../../math/engine.js';
import { mathBraille } from '../../math/speech.js';

const ueb = (text: string, grade: 1 | 2 = 1) => brailleAscii(translateText(text, { table: BRAILLE_TABLES.ueb, grade }));
const es = (text: string) => brailleAscii(translateText(text, { table: BRAILLE_TABLES.es, grade: 1 }));
const fr = (text: string) => brailleAscii(translateText(text, { table: BRAILLE_TABLES.fr, grade: 1 }));

describe('Braille ASCII', () => {
  it('writes each six-dot cell as its North American character', () => {
    expect(brailleAscii('⠮⠯⠿⠷⠾⠼⠠⠀⠁')).toBe('!&=()#, A');
    expect(asciiBraille('!&=()#, a')).toBe('⠮⠯⠿⠷⠾⠼⠠⠀⠁');
  });
});

describe('UEB grade 1', () => {
  it('marks capitals, words in capitals and their end', () => {
    expect(ueb('Hello')).toBe(',HELLO');
    expect(ueb('NASA')).toBe(',,NASA');
    expect(ueb('PDFs')).toBe(",,PDF,'S");
  });

  it('writes digits after the number sign, and a letter a–j after a number with the grade 1 sign', () => {
    expect(ueb('123')).toBe('#ABC');
    expect(ueb('2.5 kg')).toBe('#B4E KG');
    expect(ueb('3a')).toBe('#C;A');
    expect(ueb('3rd')).toBe('#CRD');
  });

  it('writes punctuation and accented letters with the accent signs', () => {
    expect(ueb('Yes, (no)!')).toBe(',YES1 "<NO">6');
    expect(ueb('"Hi"')).toBe('8,HI0');
    expect(ueb('café')).toBe('CAF^/E');
  });

  it('marks an emphasised word, and a passage past three words', () => {
    const pieces = (p: Parameters<typeof translatePieces>[0]) => brailleAscii(translatePieces(p, { table: BRAILLE_TABLES.ueb, grade: 1 }));
    expect(pieces([{ text: 'an ' }, { text: 'italic', italic: true }, { text: ' word' }])).toBe('AN .1ITALIC WORD');
    expect(pieces([{ text: 'one two three four', bold: true }])).toBe("^7ONE TWO THREE FOUR^'");
  });
});

describe('UEB grade 2', () => {
  it('writes the wordsigns and strong contractions of words standing alone', () => {
    expect(ueb('the cat and the dog', 2)).toBe('! CAT & ! DOG');
    expect(ueb('The child said that it was for you.', 2)).toBe(',! * SAID T X WAS = Y4');
    expect(ueb('THE END', 2)).toBe(',,! ,,END');
  });

  it('keeps a word that only holds a contraction uncontracted, and marks a letter standing alone', () => {
    expect(ueb('other', 2)).toBe('OTHER');
    expect(ueb('b and c', 2)).toBe(';B & ;C');
    expect(ueb('a cat', 2)).toBe('A CAT');
  });
});

describe('Spanish and French', () => {
  it('writes the Spanish accented letters, capitals and punctuation', () => {
    expect(es('Él está aquí, ¿sí?')).toBe('.!L EST( AQU/1 5S/5');
    expect(es('3a')).toBe('#C"A');
  });

  it('writes French numbers in Antoine notation after dot 6', () => {
    expect(fr('12 élèves')).toBe(',*< =L!VES');
  });
});

describe('pages', () => {
  it('writes PEF from the manuscript with the same metadata and warnings as the editable cells', async () => {
    const pef = { identifier: 'A & B', date: '2026-12-30', duplex: true };
    for (const [markdown, title] of [
      ['---\ntitle: chapter-0.md\n---\n\nTexto.', 'chapter-0.md'],
      ['Una línea.', 'First <part> & second'],
    ] as const) {
      const options = {
        chapters: [{ id: 'First <part> & second', markdown }, { id: 'b', markdown: 'Segundo capítulo.' }],
        lang: 'es', braille: { grade: 2 as const, cellsPerLine: 24, linesPerPage: 6 },
      };
      const cells = await renderToBrf(options);
      expect(cells.title).toBe(title);
      expect(cells.warnings.map(w => w.code)).toContain('gradeUnavailable');
      expect(await renderToPef(options, pef)).toEqual({
        pef: brailleToPef(cells, pef), pageCount: cells.pages.length, title,
        lang: cells.lang, warnings: cells.warnings, settings: cells.settings,
      });
    }
  });

  it('wraps words at the line width, dividing one longer than a line', () => {
    const lines = wrapCells(translateText('a few words and a verylongwordthatrunsover', { table: BRAILLE_TABLES.ueb, grade: 1 }), 12, 3, 1, '⠤');
    expect(lines.every((l) => l.length <= 12)).toBe(true);
    expect(brailleAscii(lines[0]!)).toBe('  A FEW');
    expect(lines.some((l) => l.endsWith('⠤'))).toBe(true);
  });

  const CHAPTER = `# Chapter one

The first paragraph of the chapter has enough words to run over several braille lines, so that the pages fill and break.

## Section

- an item of the list
- another item

The formula $x^2+1$ ends the chapter.
`;

  it('sets a chapter on pages of the asked size, each numbered at the right of its last line', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'c1', markdown: CHAPTER }], braille: { cellsPerLine: 20, linesPerPage: 8 } });
    expect(r.settings).toMatchObject({ code: 'ueb', grade: 1, cellsPerLine: 20, linesPerPage: 8, mathCode: 'nemeth' });
    expect(r.pages.length).toBeGreaterThan(1);
    r.pages.forEach((page, i) => {
      expect(page).toHaveLength(8);
      for (const line of page) expect(line.length).toBeLessThanOrEqual(20);
      const num = brailleAscii(page[7]!);
      expect(num.trimStart()).toBe(`#${'JABCDEFGHI'[i + 1]}`);
      expect(num).toHaveLength(20);
    });
    const ascii = r.pages.map((p) => p.map(brailleAscii));
    // The level 1 heading centered, the paragraph at cell 3, the list at cell 1.
    expect(ascii[0]![0]).toBe('    ,CHAPTER ONE');
    expect(ascii[0]![2]!.startsWith('  ,THE FIR')).toBe(true);
    const lines = ascii.flat();
    expect(lines).toContain('_4 AN ITEM OF THE');
    // BRF: CR LF line ends, a form feed after each page.
    expect(r.brf.split('\f')).toHaveLength(r.pages.length + 1);
    expect(r.brf.split('\f')[0]!.split('\r\n')).toHaveLength(9);
  }, 60_000);

  it('writes the formula in Nemeth, between the switch indicators, as the speech engine writes it', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'c1', markdown: 'Take $x^2+1$ here.' }] });
    // Initialise the independent speech oracle even when the writer uses Rust.
    await initMathEngine();
    const nemeth = await mathBraille('x^2+1', false, 'nemeth');
    expect(nemeth).toBeTruthy();
    const text = r.pages[0]!.join('');
    expect(text).toContain(`⠸⠩⠀${nemeth}⠀⠸⠱`);
    expect(r.warnings).toEqual([]);
  }, 60_000);

  it('writes a formula as its TeX in a code with no Nemeth by default', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'c1', markdown: 'Una fórmula $x+1$.' }], lang: 'es' });
    expect(r.settings).toMatchObject({ code: 'es', mathCode: 'latex' });
    expect(brailleAscii(r.pages[0]![0]!)).toContain('X');
  });

  it('starts each chapter on a page of its own and puts the notes at its end', async () => {
    const r = await renderToBrf({
      chapters: [{ id: 'a', markdown: 'One.[^n]\n\n[^n]: The note.' }, { id: 'b', markdown: 'Two.' }],
    });
    expect(r.pages).toHaveLength(2);
    const first = r.pages[0]!.map(brailleAscii);
    expect(first[0]).toBe('  ,ONE4"<#A">');
    expect(first).toContain('"<#A"> ,THE NOTE4');
    expect(brailleAscii(r.pages[1]![0]!)).toBe('  ,TWO4');
  });

  it('writes a table in the listed format and a picture as a transcriber\'s note', async () => {
    const r = await renderToBrf({
      chapters: [{ id: 'a', markdown: '| Name | Age |\n|---|---|\n| Ann | 30 |\n\n::resource{id=\"map\"}' }],
      resources: [{ id: 'map', typeId: 'figure', kind: 'bitmap', caption: 'A map', altText: 'Roads and rivers', createdAt: 0, updatedAt: 0 }],
    });
    const lines = r.pages.flat().map(brailleAscii);
    expect(lines).toContain(',ANN');
    expect(lines).toContain('  ,AGE3 #CJ');
    expect(lines.some((l) => l.includes('@.<') && l.includes(',ROADS'))).toBe(true);
  });

  it('writes grade 1 for a code with no grade 2, and says so', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'a', markdown: 'Hola.' }], braille: { code: 'es', grade: 2 } });
    expect(r.settings.grade).toBe(1);
    expect(r.warnings.map((w) => w.code)).toEqual(['gradeUnavailable']);
  });

  it('writes the pages as PEF', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'a', markdown: '---\ntitle: Book\n---\nText.' }] });
    const pef = brailleToPef(r, { date: '2026-12-13' });
    expect(pef).toContain('<pef version="2008-1" xmlns="http://www.daisy.org/ns/2008/pef">');
    expect(pef).toContain('<volume cols="40" rows="25" rowgap="0" duplex="false">');
    expect(pef).toContain('<dc:title>Book</dc:title>');
    expect(pef.match(/<page>/g)).toHaveLength(r.pages.length);
    expect(pef).not.toMatch(/<row>[^<]* /);
  });
});

describe('settings', () => {
  it('takes the code from the book\'s language and the math code from the code', () => {
    expect(resolveBrailleConfig(undefined, 'en-US')).toEqual({ code: 'ueb', grade: 1, cellsPerLine: 40, linesPerPage: 25, mathCode: 'nemeth' });
    expect(resolveBrailleConfig({}, 'fr').code).toBe('fr');
    expect(resolveBrailleConfig({ code: 'ueb', cellsPerLine: 500, linesPerPage: 2 }, 'es')).toMatchObject({ code: 'ueb', cellsPerLine: 100, linesPerPage: 5, mathCode: 'nemeth' });
  });

  it('strips the values that restate a default', () => {
    expect(stripBrailleDefaults({ code: 'auto', grade: 1, cellsPerLine: 40 })).toBeUndefined();
    expect(stripConfigDefaults({ braille: { grade: 2, linesPerPage: 25 } }).braille).toEqual({ grade: 2 });
  });
});
