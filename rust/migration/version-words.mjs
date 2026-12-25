// Maintenance only. Take the words of the version switcher of an HTML page
// from 1.x, for the languages that have words for the exercises.
import { readFileSync, writeFileSync } from 'node:fs';
import { strict as assert } from 'node:assert';
import { versionSwitchWords } from '../../packages/postext/dist/index.js';
const folder = new URL('../crates/engine/data/', import.meta.url);
const tags = Object.keys(JSON.parse(readFileSync(new URL('course/labels.json', folder), 'utf8')));
const english = versionSwitchWords('en');
const words = {};
for (const tag of [...tags, 'zh-hant'].sort()) {
  const own = versionSwitchWords(tag);
  if (tag === 'en' || own !== english) words[tag] = own;
}
const text = JSON.stringify(words, null, 1) + '\n';
const file = new URL('version-words.json', folder);
if (process.argv.includes('--write')) writeFileSync(file, text);
else assert.equal(readFileSync(file, 'utf8'), text);
console.log(Object.keys(words).length + ' languages');
