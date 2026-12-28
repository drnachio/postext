// The chapters of the published books as the 1.x CLI hands them to the engine,
// with the settings, pictures and faces of each book. For every book it writes
// OUT/BOOK.in.jsonl, to be laid out by reference.mjs and by the example
// document_tree, and OUT/BOOK.faces.json, for POSTEXT_BOOK_FACES.
// Of a book with 45 chapters or more it takes the first 12 and 12 of the rest.
//
//   bun rust/migration/tree/presets.ts OUT [BOOK…]
import { appendFileSync, mkdirSync, readdirSync, existsSync, writeFileSync } from 'node:fs';
import { loadBook } from '../../../packages/postext-cli/src/input';

const [out, ...asked] = process.argv.slice(2);
if (!out) throw new Error('usage: presets.ts OUT [BOOK…]');
const presets = new URL('../../../apps/web/public/presets/', import.meta.url).pathname;
const books = asked.length ? asked : readdirSync(presets).filter((b) => existsSync(`${presets}${b}/preset.json`));
// The command line without flags, and a report that says nothing.
const flags: any = new Proxy({}, { get: (_, k) => (k === 'positionals' ? [] : k === 'list' ? () => [] : () => undefined) });
const report: any = new Proxy({}, { get: (_, k) => (k === 'time' ? (_name: string, run: () => unknown) => run() : () => {}) });

mkdirSync(out, { recursive: true });
let count = 0;
for (const book of books) {
  const loaded: any = await loadBook([presets + book], flags, report);
  const { cover, folio, production, ...config } = loaded.config;
  const faces = loaded.fonts.map((f: any) => ({
    family: f.family, weight: f.weight, style: f.style, file: `${presets}${book}/${f.file}`,
  }));
  writeFileSync(`${out}/${book}.faces.json`, JSON.stringify(faces));
  writeFileSync(`${out}/${book}.in.jsonl`, '');
  let chapters = loaded.chapters;
  if (chapters.length >= 45) {
    const step = Math.max(1, Math.floor(chapters.length / 12));
    chapters = chapters.filter((_: any, i: number) => i < 12 || (i - 12) % step === 0);
  }
  // A design of the settings can name a picture that no chapter names.
  const settings = JSON.stringify(config);
  for (const c of chapters) {
    const resources = loaded.resources.filter(
      (r: any) => c.markdown.includes(r.id) || settings.includes(JSON.stringify(r.id)),
    );
    const key = `${book}/${c.file.split('/').pop()}`;
    appendFileSync(`${out}/${book}.in.jsonl`, `${JSON.stringify({ key, markdown: c.markdown, config, resources })}\n`);
    count++;
  }
}
console.log(`${count} chapters of ${books.length} books`);
process.exit(0);
