// Feed the public API its own regression vocabulary and optional book data.
// Output is a stream for the native comparison, never a golden update.
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import { strict as assert } from 'node:assert';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const p = await import(pathToFileURL(require.resolve('postext')).href);
assert.equal(p.activeEngineKind(), process.env.POSTEXT_ENGINE);
const test = new URL('../../packages/postext/src/__tests__/', import.meta.url);
const tokens = new Set([
  'office', 'handwriting', 'typography', 'o’clock', 'l’opportunité', 'l’alba',
  'dell’acqua', 's’havia', 'ciència', 'l·l', 'l’alineació', 'l’illa', 'авто́бус', 'авто­бус',
  'mare/terra', 'alpha-beta', 'réédition', 'O’Brien', 'hors-d’œuvre', 'молоко́',
  'صناعة', 'Azərbaycan', 'üniversitesi', 'Ελλάδα', 'Ὀδύσσεια', 'İstanbul',
  'كتابEnglish', 'Ιστορία', '🌍typography', 'a­greement', 'zoológica',
]);
function collect(source, target) {
  for (const [,value] of source.matchAll(/['"]([\p{L}\p{M}’ʼ·/-]{4,80})['"]/gu)) {
    target.add(value.replaceAll('-', ''));
  }
}
for (const file of readdirSync(new URL('hyphenation/', test)).sort()) {
  if (file.endsWith('.ts')) collect(readFileSync(new URL('hyphenation/' + file, test), 'utf-8'), tokens);
}
const sets = new Map(p.HYPHENATION_LOCALES.map(lang => [lang, new Set(tokens)]));
if (process.argv[2]) {
  const {createReadStream} = await import('node:fs');
  for await (const line of createInterface({input:createReadStream(process.argv[2])})) {
    const {locale,chapters} = JSON.parse(line);
    const set = sets.get(p.matchHyphenationLocale(locale));
    if (!set || set.size >= 10000) continue;
    for (const {markdown} of chapters) {
      for (const [word] of markdown.matchAll(/[\p{L}\p{M}’'ʼ·\u00ad\u200c\u200d]{4,64}/gu)) {
        set.add(word);
        if (set.size >= 10000) break;
      }
    }
  }
}
for (const [lang,words] of sets) {
  for (const text of words) {
    if (!text) continue;
    console.log(JSON.stringify({lang,text,result:p.hyphenateByDictionary(text,lang)}));
  }
}
await p.loadWordLists();
const phrases = new Set(['ภาษาไทยเป็นภาษาที่สวยงาม','ພາສາລາວ','ភាសាខ្មែរ','မြန်မာစာမြန်မာစကား',
  'A🌍ภาษาไทยเป็นภาษา និងភាសាខ្មែរ','中文ภาษาไทยเป็นภาษาที่สวยงาม၊မြန်မာစာမြန်မာစကား']);
for (const m of readFileSync(new URL('measure/wordListBreaks.test.ts', test),'utf8').matchAll(/['"]([^'"\n]*[\u0e01-\u0eff\u1000-\u109f\u1780-\u17ff][^'"\n]*)['"]/g)) phrases.add(m[1]);
for (const text of phrases) console.log(JSON.stringify({lang:null,text,result:[...p.wordListBreaks(text)]}));
