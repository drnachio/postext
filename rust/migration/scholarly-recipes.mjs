// Feed the same editions to the installed package as to the CLI in
// scholarly-recipes.py. Resolve even the worker from that installation.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

const require = createRequire(resolve(process.argv[2], 'package.json'));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const {packagedLayoutModule} = await load('postext/worker');
assert(await packagedLayoutModule() instanceof WebAssembly.Module);
const {openBundle, initMathEngine} = await load('postext');
await initMathEngine();
const {jatsDocument, bitsDocument} = await load('postext/jats');

for (const {file, locale, version} of JSON.parse(readFileSync(0, 'utf8'))) {
  const book = await openBundle(readFileSync(file), {locale});
  const config = {...book.config, locale: book.config.locale ?? book.locale};
  if (version) config.conditions = {...config.conditions, active: version};
  const source = {
    chapters: book.chapters.map(({file: id, markdown}) => ({id, markdown})),
    config, resources: book.resources, resourceBytes: id => book.files.get(id), start: book.start,
  };
  const entry = {};
  for (const tagSet of ['archiving', 'publishing']) {
    entry[tagSet] = (await jatsDocument({...source, jats: {tagSet}})).xml;
  }
  entry.bits = (await bitsDocument({...source, title: book.name})).xml;
  process.stdout.write(JSON.stringify(entry) + '\n');
}
