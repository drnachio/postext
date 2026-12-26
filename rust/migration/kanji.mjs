// Order of the kanji in Japanese, read from the collation data of Node's ICU
// (CLDR "ja"): those that depart from the order of the root, in UTF-16.
//   node migration/kanji.mjs > crates/engine/data/kanji.bin
const kanji = [];
for (let cp = 0x4e00; cp < 0xa000; cp++) {
  const c = String.fromCodePoint(cp);
  if (/\p{sc=Han}/u.test(c)) kanji.push(c);
}
const japanese = new Intl.Collator('ja').compare;
const sorted = kanji.sort(japanese);
// The language lists its kanji first and leaves the rest to the root.
const root = new Intl.Collator('en').compare;
let end = sorted.length;
while (end > 1 && root(sorted[end - 2], sorted[end - 1]) < 0) end--;
process.stdout.write(Buffer.from(sorted.slice(0, end - 1).join(''), 'utf16le'));
