// `sandbox_import_chapters`: the chapters of other files (.postext books,
// Markdown chapters) joined to the book on screen, each in its place, as the
// Chapters panel's "Import chapters…" does (#1727, #1886). The files are
// read as the dialog reads them (presets/partFiles.ts) and the plan is
// postext's (`planPartJoin`), the one `postext join` follows on a bundle's files.

import { bookNumbers, choiceProblems, partChapters, proposeChoices, renameProblems, replacedChapter, resourceClashes, type PartAction, type PartChoice, type PartProblem } from 'postext/bundle';
import { joinPart, openBook, partSide } from '../../../presets/partBundle.js';
import { readPartFiles, type PartImportFile } from '../../../presets/partFiles.js';
import { dispatchAndWait, type SandboxToolHost } from '../../host.js';
import { ToolError, type WebMcpTool } from '../../modelContext.js';
import { fileParam, layoutAnswer, WAIT_PARAM } from '../book.js';
import { readFileInput, type FileInput } from '../resources.js';

const PROBLEM_TEXT: Record<PartProblem, string> = {
  noSuchChapter: 'no chapter of the book has that number to replace',
  sameNumber: 'its number is taken (by the book or another chapter of the file): replace it, or choose another',
  badNumber: 'the number must be 1 or more',
  unnumbered: 'it has no numbered heading, so the chapters after the one it replaces would lose a number: add it instead',
  samePlace: 'another chapter of the files takes the place of that chapter',
};

export function partTools(host: SandboxToolHost): WebMcpTool[] {
  const { store } = host;

  const importChapters: WebMcpTool = {
    name: 'sandbox_import_chapters',
    title: 'Sandbox: import chapters into the book',
    description: "Join chapters from other files to the book on screen — .postext books (a part of the book made or edited apart) and Markdown chapters, several at once — as the Chapters panel's \"Import chapters…\" does. Each file is counted on its own. A chapter keeps the number the layout gives it ({startAt=…}, else the one after the numbered chapter before; a heading style with numbered: false counts for nothing); a Markdown chapter whose heading states none takes the number its file is named after (03-….md), else the one after the book's last. A numbered chapter takes the place of the book's chapter with that number (replace), or is added at its place, a new one past the book's last before the back matter (add), or is left out (skip); its heading is given the number it goes to ({startAt=…}) when its place does not give it that number. A chapter with no numbered heading (a cover, a dedication, a bibliography) is placed by position (at): in place of the book's unnumbered chapter of the same title, else where its file puts it (after the numbered chapter before it, 00-….md with the front matter). The resources its text uses come along; one named as a resource the book's other chapters still use is renamed (renames, else the name proposed), with every reference to it. The design stays the book's: of the files' settings only the font families the book lacks are taken. Run it first with inspect: true — it changes nothing and answers with each chapter's number, what is proposed for it and where it would go, the clashing resources with their proposed names and the fonts that would be added.",
    inputSchema: {
      type: 'object',
      properties: {
        file: fileParam('A .postext or Markdown (.md) file the chapters come from.'),
        files: { type: 'array', items: fileParam('A .postext or Markdown (.md) file.'), description: 'Several files at once, in place of file. Their chapters are listed in the order of the file names.' },
        inspect: { type: 'boolean', description: 'Answer with the chapters and what is proposed for them, changing nothing.' },
        chapters: {
          type: 'array',
          description: "What becomes of each chapter of the files, in the order inspect lists them (one entry each). Left out: what inspect proposes.",
          items: {
            type: 'object',
            properties: {
              action: { type: 'string', enum: ['add', 'replace', 'skip'] },
              number: { type: 'integer', minimum: 1, description: 'For a numbered chapter, its number in the book: where it is added, or which chapter it replaces. Left out: its own.' },
              at: { type: 'integer', minimum: 0, description: "For a chapter with no number, the book's chapter (its position, from 1, as inspect's book lists it) it replaces, which must have no number either, or is added after; 0 adds it before the first. Left out: the place proposed." },
            },
            required: ['action'],
            additionalProperties: false,
          },
        },
        renames: { type: 'object', additionalProperties: { type: 'string' }, description: 'For a clashing resource, the id it takes in the book instead of the one proposed: { "fig-1-1": "fig-5-1" }.' },
        wait: WAIT_PARAM,
      },
      additionalProperties: false,
    },
    annotations: { consequentialHint: true },
    execute: async (args, { signal }) => {
      const inputs = (args.files as FileInput[] | undefined) ?? (args.file ? [args.file as FileInput] : []);
      if (inputs.length === 0) throw new ToolError('Give the file the chapters come from (file), or several (files).');
      const picked: PartImportFile[] = [];
      for (const input of inputs) {
        const file = await readFileInput(input, signal);
        // A Markdown file given by its media type alone is read as one.
        const name = file.name || (/markdown/i.test(file.type) ? 'chapter.md' : 'part.postext');
        picked.push({ name: !/\.[^./\\]+$/.test(name) && /markdown/i.test(file.type) ? `${name}.md` : name, bytes: new Uint8Array(await file.arrayBuffer()) });
      }
      const s = store.getSnapshot();
      const { part, failed } = await readPartFiles(picked, s, (n) => s.labels.chapterUntitled.replace('__n__', String(n)));
      if (!part || failed.length > 0) throw new ToolError(`These files could not be read as a .postext book or a Markdown chapter: ${(failed.length > 0 ? failed : picked.map((f) => f.name)).join(', ')}.`);
      const book = openBook(s);
      const side = partSide(part);
      const proposed = proposeChoices(book, side, { placeUnnumbered: true });
      const info = partChapters(side);
      const given = args.chapters as { action: PartAction; number?: number; at?: number }[] | undefined;
      if (given && given.length !== info.length) throw new ToolError(`The files have ${info.length} chapter(s); chapters needs one entry for each, in the order inspect lists them.`);
      const choices: PartChoice[] = given
        ? given.map((g, i) => {
          if (info[i]!.number !== null || (g.at === undefined && g.number !== undefined)) return { action: g.action, number: g.number ?? info[i]!.number ?? 0 };
          // A chapter with no number goes by position: the tool counts the book's chapters from 1.
          const at = g.at !== undefined ? g.at - 1 : proposed[i]!.at;
          return { action: g.action, number: proposed[i]!.number, ...(at !== undefined ? { at } : {}) };
        })
        : proposed;
      const renames = (args.renames as Record<string, string> | undefined) ?? {};
      const clashes = resourceClashes(book, side, choices);
      const problems = choiceProblems(book, side, choices);
      const badNames = renameProblems(book, side, choices, renames);
      const names = [...new Set(part.sources)];
      const describe = () => ({
        chapters: info.map((c, i) => {
          const choice = choices[i]!;
          const at = replacedChapter(book, choice);
          const after = choice.action === 'add' && c.number === null && choice.at !== undefined ? choice.at : undefined;
          return {
            chapter: i + 1, title: c.title, number: c.number, resources: c.resources,
            ...(names.length > 1 ? { file: part.sources[i] } : {}),
            action: choice.action,
            ...(c.number !== null || choice.at === undefined ? { to: choice.number } : { at: choice.at + 1 }),
            ...(at >= 0 && at < book.chapters.length ? { replaces: { chapter: at + 1, title: book.chapters[at]!.title } } : {}),
            ...(after !== undefined && after >= 0 && after < book.chapters.length ? { after: { chapter: after + 1, title: book.chapters[after]!.title } } : {}),
          };
        }),
        book: ((numbers) => book.chapters.map((c, i) => ({ chapter: i + 1, number: numbers[i], title: c.title })))(bookNumbers(book)),
        clashes: clashes.map((c) => ({ id: c.id, renamedTo: renames[c.id] ?? c.rename })),
        ...(problems.length > 0 ? { problems: problems.map((p) => ({ chapter: p.chapter + 1, problem: p.problem })) } : {}),
        ...(badNames.length > 0 ? { badNames } : {}),
      });
      const file = names.join(', ');
      if (args.inspect) return { imported: false, file, ...describe() };
      if (problems.length > 0) {
        throw new ToolError(`The choices do not fit the book: ${problems.map((p) => `chapter ${p.chapter + 1} of the files, ${PROBLEM_TEXT[p.problem]}`).join('; ')}.`);
      }
      if (badNames.length > 0) {
        throw new ToolError(`These resources cannot take the names given (an id of letters, digits, _ . : -, free in the book and the files): ${badNames.join(', ')}.`);
      }
      const joined = await joinPart(s, part, choices, renames, async (action) => { await dispatchAndWait(host, action); });
      return { imported: true, file, ...joined, ...(await layoutAnswer(host, args.wait, signal)) };
    },
  };

  return [importChapters];
}
