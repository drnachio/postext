// Compare the native trees of turned.py with live sessions, including
// the binary tree a consumer sees after editing and undoing a title.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {postext, exportsOf, SessionLibrary} from '../session-client.mjs';

const [work, ...paths] = process.argv.slice(2);
if (!paths.length) throw Error('usage: node turned.mjs WORK session.wasm [addon.node]');
const {decodeCompactValue} = await postext();
const read = file => readFileSync(resolve(work, file + '.jsonl'), 'utf8').trimEnd().split('\n').map(JSON.parse);
const cases = read('cases');
const native = read('native');
assert.equal(cases.length, 322);
assert.equal(cases.length, native.length);
// Match the small face collection used by document_tree with a .json input.
// The frame fingerprint includes every registered font, even unused ones.
const faces = [];
for (const family of ['EB Garamond', 'Open Sans']) {
  for (const style of ['400', '400i', '600', '700', '700i']) {
    if (family === 'EB Garamond' && style === '600') continue;
    const file = family.replace(' ', '') + '-' + style + '.ttf';
    const bytes = readFileSync(new URL('../../../packages/postext-cli/fonts/' + file, import.meta.url));
    faces.push([bytes, {family, weight: parseInt(style, 10), italic: style.endsWith('i')}]);
  }
}
const comicFaces = JSON.parse(readFileSync(new URL('../openers/comic-faces.json', import.meta.url), 'utf8'));
for (const {family, file, weight, style} of comicFaces) {
  if (family !== 'Bangers' && family !== 'Comic Neue') continue;
  const bytes = readFileSync(new URL('../../../' + file, import.meta.url));
  faces.push([bytes, {family, weight, italic: style === 'italic'}]);
}

for (const path of paths) {
  const library = new SessionLibrary(await exportsOf(path));
  const open = (markdown, config) => {
    const s = library.session();
    for (const [bytes, options] of faces) s.registerFont(bytes, options);
    s.open(markdown, {config});
    s.compose();
    return s;
  };
  let edits = 0;
  for (const [i, {key, markdown, config}] of cases.entries()) {
    assert.equal(native[i].key, key);
    const s = open(markdown, config);
    try {
      const first = s.documentTree();
      const tree = decodeCompactValue(first);
      assert.deepEqual(tree.pages, native[i].tree.pages, key);
      const word = 'Several';
      const at = markdown.indexOf(word);
      if (at < 0) continue;
      const next = 'Fewer';
      s.edit({chapter: 0, start: at, end: at + word.length, text: next});
      const fresh = open(markdown.replace(word, next), config);
      try {
        assert.deepEqual(s.documentTree(), fresh.documentTree(), key + ' edit');
      } finally {
        fresh.close();
      }
      s.edit({chapter: 0, start: at, end: at + next.length, text: word});
      assert.deepEqual(s.documentTree(), first, key + ' undo');
      edits++;
    } finally {
      s.close();
    }
  }
  assert.equal(edits, 48);
  console.log(path, cases.length, 'page trees,', edits, 'title edits and undos');
}
