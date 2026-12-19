// Read the JSONL emitted by project-host.mjs. Record parser output before
// shaping, separately from any layout-normalization pass.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';
import { strict as assert } from 'node:assert';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const p = await load('postext');
const {chapterParseOptions} = await load('postext/bundle');
const backend = p.activeEngineKind();
assert.equal(backend, process.env.POSTEXT_ENGINE);
let chapters = 0, blocks = 0, milliseconds = 0, characters = 0;
const kinds = {};
for await (const line of createInterface({input:process.stdin})) {
  const {file,request,config,chapters:source} = JSON.parse(line);
  for (const chapter of source) {
    const {content,contentOffset} = p.extractFrontmatter(chapter.markdown);
    const options = chapterParseOptions(chapter.markdown,config);
    const start = performance.now();
    const result = p.parseMarkdownWithIssues(content,options);
    const elapsed = performance.now() - start;
    milliseconds += elapsed;
    blocks += result.blocks.length;
    characters += content.length;
    ++chapters;
    for (const block of result.blocks) kinds[block.type] = (kinds[block.type] ?? 0) + 1;
    const row = {file,request,chapter:chapter.file,contentOffset,elapsed, ...result};
    if (!process.stdout.write(JSON.stringify(row)+'\n')) await new Promise(resolve=>process.stdout.once('drain',resolve));
  }
}
console.error(JSON.stringify({version:p.POSTEXT_VERSION,backend,chapters,blocks,kinds,characters,milliseconds}));
