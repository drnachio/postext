// Compare a small, untracked Markdown probe with the published parser.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const load = name => import(pathToFileURL(require.resolve(name)).href);
const {extractFrontmatter,parseMarkdownWithIssues} = await load('postext');
const {chapterParseOptions} = await load('postext/bundle');
const markdown = readFileSync(0,'utf8');
const {content,contentOffset} = extractFrontmatter(markdown);
const options = chapterParseOptions(markdown,JSON.parse(process.argv[2] ?? '{}'));
const {blocks,issues}=parseMarkdownWithIssues(content,options);
console.log(JSON.stringify({contentOffset,options,issues}));
for (const block of blocks) {
  const {sourceMap,...rest}=block;
  console.log(JSON.stringify(rest), sourceMap?.length <= 128 ? JSON.stringify(sourceMap) : '');
}
