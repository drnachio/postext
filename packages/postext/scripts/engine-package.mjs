// Make a reference build in a 1.x checkout, or a Rust-only distribution.
// Versions >=2 always select the latter. Never add a runtime flag to
// switch engines in an installed package.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
const { values } = parseArgs({ options: {
  dir: { type: 'string' }, native: { type: 'boolean' }, verify: { type: 'boolean' }, reference: { type: 'boolean' },
} });
const dir = resolve(values.dir ?? join(here, '../dist'));
const pkg = dirname(dir);
const info = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8'));
if (info.name !== 'postext' || join(pkg, 'dist') !== dir) throw new Error('expected the postext dist directory');
const cache = join(pkg, '.postext-build');
const graph = join(cache, 'modules.json');
const receipt = join(cache, 'distribution.json');
if (values.reference && (values.native || values.verify)) throw new Error('a reference build cannot be distributed');
const native = !values.reference && (values.native || process.env.POSTEXT_WEB_WASM || Number(info.version.split('.')[0]) >= 2);
const selected = [
  ['braille/document', 'native'],
  ['braille/index', 'native'],
  ['music/system', 'native'],
  ['diagrams/reader', 'native'],
  ['diagrams/render', 'native'],
  ['jats/document', 'native'],
  ['jats/bits/document', 'native'],
  ['word/semantic/index', 'native'],
  ['word/ommlWrite/start', 'native'],
  ['math/provider', 'native'],
  ['word/roundtrip/apply', 'native'],
  ['word/roundtrip/reading/rebuild', 'native'],
  ['word/roundtrip/reading/detect', 'native'],
  ['pipeline/build', 'native'],
  ['pipeline/resources/diagramPreview', 'native'],
  ['ahead/layoutAhead', 'native'],
  ['design/cjkParagraph', 'native'],
  ['measure/plain', 'native'],
  ['measure/rich/measure', 'native'],
  ['measure/wordLists/index', 'native'],
  ['hyphenation/hyphenate', 'native'],
  ['knuthPlass/breakpoints', 'native'],
  ['knuthPlass/wasm/source', 'web'],
];
// These modules initialize only the reference composer's tables, callbacks
// and caches. A re-export can reach them without using any of their exports.
// The package check below must still fail if a live import brings them back.
const referenceState = new Set([
  'measure/cjk/rubyLift.js',
  'measure/rtl/joiningGroups.js',
  'measure/rtl/kashidaBuiltins.js',
  'measure/rtl/kashidaPatterns.js',
  'pipeline/blocks/editingLines.js',
  'pipeline/blocks/placement.js',
  'pipeline/callouts/calloutLayout/inputs.js',
  'pipeline/callouts/calloutLayout/layoutCallout.js',
  'pipeline/columns/bandCaps.js',
  'pipeline/contents/indexDirective/blocks.js',
  'pipeline/contents/indexDirective/tree.js',
  'pipeline/contents/toc.js',
  'pipeline/floats/textWrap.js',
  'pipeline/pages/headerFooter/designMeasure.js',
  'pipeline/text/dropCap.js',
]);
const engine = 'knuthPlass/wasm/postext.wasm';
const writers = 'knuthPlass/wasm/postext-writers.wasm';
const reference = /^(?:math\/(?:mathjax|cyrillicGlyphs|markup|svgAst)\.js|hyphenation\/(?:patterns\/.*|liang|letterRuns|cyrillic)\.js|measure\/wordLists\/(?:lists|segment|wasm)\.js|ahead\/(?:breaks|levers|places|whole)\.js|pipeline\/build\/(?:drivers|balanced|pass|passReuse)\.js|pipeline\/build\/pass\/|knuthPlass\/(?:breakpoints\/limited|wasm\/bytes\.generated)\.js)/;
const run = (script, ...args) => execFileSync(process.execPath, [join(root, script), ...args], { stdio: 'inherit' });

function files(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap(entry => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return files(path);
    if (!entry.isFile()) throw new Error(`unexpected link or special file in dist: ${path}`);
    return [relative(dir, path).split(sep).join('/')];
  });
}
function hash(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
function engineHash() {
  const actual = hash(join(dir, engine));
  if (process.env.POSTEXT_WEB_SHA256 && actual !== process.env.POSTEXT_WEB_SHA256) {
    throw new Error('the packaged engine does not match the requested WASM build');
  }
  const extra = hash(join(dir, writers));
  if (process.env.POSTEXT_WRITERS_SHA256 && extra !== process.env.POSTEXT_WRITERS_SHA256) {
    throw new Error('the publication module does not match the requested WASM build');
  }
  return actual;
}
async function inventory() {
  const list = files(dir).sort();
  const { chunks, rendered } = JSON.parse(readFileSync(graph, 'utf8'));
  const modules = new Set(Object.values(chunks).flat());
  for (const file of [...modules, ...list]) {
    if (reference.test(file)) throw new Error(`reference engine in distribution: ${file}`);
  }
  for (const file of [...rendered, ...list]) {
    if (referenceState.has(file)) throw new Error(`reference layout state in distribution: ${file}`);
    // A public type may refer to a declaration in one of these folders.
    // Only implementation modules contribute executable layout code.
    if (/^diagrams\/(?:paint|layout|mermaid|d2|dot|plantuml)\/.*\.js$/.test(file)) {
      throw new Error(`reference diagram code in distribution: ${file}`);
    }
    if (file === 'music/flatten.js') {
      throw new Error(`reference score renderer in distribution: ${file}`);
    }
    if (/^word\/semantic\/(?!(?:index|design\/names|media\/choice)\.js$).+\.js$/.test(file)) {
      throw new Error(`reference editable Word writer in distribution: ${file}`);
    }
    // Review matching, alignment and merging belong to Rust. Preserve
    // only the three public calls and copying back changed fields.
    if (file.startsWith('word/roundtrip/') && file.endsWith('.js')
        && !/^word\/roundtrip\/(?:apply|fields\/targets|reading\/(?:detect|rebuild))\.js$/.test(file)) {
      throw new Error(`reference Word review in distribution: ${file}`);
    }
    if (/^jats\/(?:(?:back|body|front)\/.+|bits\/(?:lists|meta|structure)|context|prepare)\.js$/.test(file)) {
      throw new Error(`reference scholarly writer in distribution: ${file}`);
    }
    if (/^braille\/(?:citations|context|inline|math|pager|parts|placed|translate|walk)\.js$/.test(file)) {
      throw new Error(`reference Braille writer in distribution: ${file}`);
    }
    if (/^measure\/(?:plain\/.*|rich\/(?:measureWasm|tokenize|wordBreaks|wordRest|wordSplit|greedyRules)|cjk\/cjkCompose(?:Wasm|\/.*)?)\.js$/.test(file)) {
      throw new Error(`reference paragraph composer in distribution: ${file}`);
    }
    if (file.endsWith('.js') && /^pipeline\/(?:build\/passTapes?|resources\/resourceLayout\/(?:resourceBlock|tableLayout)|blocks\/measureContentBlock|composedPages\/composedLayout)(?:\.js|\/)/.test(file)) {
      throw new Error(`reference layout helper in distribution: ${file}`);
    }
  }
  for (const module of ['math/provider.js', 'word/ommlWrite/start.js', 'vdt/nativeLayout.js', 'session/index.js', 'music/system.js', 'music/drawing.js', 'diagrams/reader.js', 'diagrams/render.js', 'braille/document.js', 'braille/index.js', 'jats/record.js', 'word/semantic/index.js', 'word/roundtrip/apply.js', 'word/roundtrip/reading/rebuild.js', 'word/roundtrip/reading/detect.js', 'word/semantic/design/names.js', 'word/semantic/media/choice.js', 'pipeline/build.js', 'pipeline/nativeParagraph.js', 'knuthPlass/wasm/source.js', 'pipeline/resources/diagramPreview.js']) {
    if (!modules.has(module) || !rendered.includes(module)) throw new Error(`native build missing ${module}`);
  }
  for (const file of list) {
    if (file.endsWith('.js') && !Object.hasOwn(chunks, file)) throw new Error(`untracked script: ${file}`);
    if (file.endsWith('.wasm') && file !== engine && file !== writers && file !== 'shaping/harfbuzz-subset.wasm') {
      throw new Error(`unexpected WASM module: ${file}`);
    }
  }
  for (const [path, aliases] of Object.entries(info.exports)) {
    if (path.includes('*') || path === './package.json') continue;
    for (const target of typeof aliases === 'string' ? [aliases] : Object.values(aliases)) {
      if (!list.includes(target.replace(/^\.\/dist\//, ''))) throw new Error(`missing export: ${target}`);
    }
  }
  if (!list.includes('LANGUAGE_NOTICES.txt')) throw new Error('missing language data notices');
  engineHash();
  const bytes = readFileSync(join(dir, engine));
  const module = new WebAssembly.Module(bytes);
  if (WebAssembly.Module.imports(module).length) throw new Error('the engine must be self-contained');
  const { exports: api } = new WebAssembly.Instance(module);
  if (api.px_version() !== 1 || typeof api.lb_break !== 'function') throw new Error('expected a combined session and kernel module');
  const { SessionLibrary } = await import(pathToFileURL(join(dir, 'session/index.js')).href);
  const session = new SessionLibrary(api).session();
  try {
    const capabilities = session.capabilities();
    if (!capabilities.braillePages || !capabilities.brailleText) throw new Error('missing Braille writer or text queries');
    if (!capabilities.scoreSystem) throw new Error('missing native score rendering');
    if (!capabilities.formula || !capabilities.formulaOmml) throw new Error('missing standalone formulas');
    // These are synchronous, including in the freshly installed layout
    // module before its paired writer functions have been linked.
    const options = { tex: 'x^2', display: false };
    const convert = format => session.request('formula', { ...options, format, em: 16 });
    if (!convert('drawing').paths.length || !convert('mathml').mathml.includes('<msup>') ||
        !convert('omml').includes('<m:sSup>')) throw new Error('incomplete standalone formula support');
    if (!capabilities.bundledFonts || !capabilities.bundledFallbacks) throw new Error('missing default fonts');
    if (!capabilities.diagramParse || !capabilities.diagramRender || !capabilities.diagramPreview || !capabilities.editingLayout || !capabilities.printedExerciseStyles) throw new Error('missing editor capabilities');
    if (!capabilities.measureParagraph || !capabilities.usesCjkCells || !capabilities.wordListBreaks || !capabilities.hyphenate || !capabilities.citedNames) throw new Error('missing language queries');
    if (!capabilities.writersPending || capabilities.formats.length) throw new Error('expected deferred publication');
    session.bundledFonts();
    session.open('# In process\n\nOne paragraph.');
    if (session.compose().pages !== 1) throw new Error('failed to compose with the packaged module');
    await session.loadWriters();
    if (!session.capabilities().formats.includes('pdf') || Buffer.from(session.export('pdf')).toString('ascii', 0, 5) !== '%PDF-') {
      throw new Error('failed to publish with the packaged module');
    }
  } finally {
    session.close();
  }
  const entries = list.map(file => [file, hash(join(dir, file))]);
  return JSON.stringify({ version: info.version, graph: hash(graph), files: entries });
}

if (!values.verify) {
  mkdirSync(cache, { recursive: true });
  for (const path of [graph, receipt]) rmSync(path, { force: true });
  for (const [target, suffix] of selected) {
    for (const ext of ['js', 'd.ts']) {
      const from = join(dir, `${target}.${suffix}.${ext}`);
      if (native) renameSync(from, join(dir, `${target}.${ext}`));
      else rmSync(from);
    }
  }
  if (native) {
    for (const file of files(dir).filter(path => reference.test(path) && path.endsWith('.js'))) rmSync(join(dir, file));
    // The WASM contains derived metrics, outlines and TeX dictionaries.
    const tex = join(root, 'rust/crates/engine/data/tex');
    const notices = ['NOTICE', 'LICENSE', 'GUST-FONT-LICENSE.txt'].map(file => readFileSync(join(tex, file), 'utf8'));
    writeFileSync(join(dir, 'math/THIRD_PARTY_LICENSES.txt'), notices.join('\n'));
    // Publish the engine's exact tables for callers inspecting cells or
    // deriving a custom code. The comparison tables stay in the checkout.
    const { ueb, es, fr, wordsigns } = JSON.parse(readFileSync(join(root, 'rust/crates/engine/data/braille.json'), 'utf8'));
    writeFileSync(join(dir, 'braille/codes.js'),
      `export const CODE_TABLES = ${JSON.stringify({ ueb, es, fr })};\nexport const UEB_WORDSIGNS = ${JSON.stringify(wordsigns)};\n`);
    const wasm = process.env.POSTEXT_WEB_WASM;
    if (wasm) {
      copyFileSync(wasm, join(dir, engine));
      copyFileSync(`${wasm}.writers.wasm`, join(dir, writers));
    } else {
      run('rust/scripts/session-wasm.mjs', join(dir, engine), '--web');
      renameSync(join(dir, `${engine}.writers.wasm`), join(dir, writers));
    }
    const id = engineHash().slice(0, 16);
    writeFileSync(join(dir, 'knuthPlass/wasm/target.js'),
      `export const packagedLayoutId = ${JSON.stringify(id)};\nexport const packagedLayout = true;\n`);
    copyFileSync(join(root, 'rust/crates/engine/data/LANGUAGE_NOTICES.txt'), join(dir, 'LANGUAGE_NOTICES.txt'));
    for (const face of ['EBGaramond', 'OpenSans']) {
      const file = `OFL-${face}.txt`;
      copyFileSync(join(root, 'packages/postext-cli/fonts', file), join(dir, file));
    }
  } else {
    run('packages/postext/scripts/bundle-mathjax.mjs', '--dir', dir);
  }
  const options = native ? ['--graph', graph, ...[...referenceState].flatMap(file => ['--pure', file])] : ['--keep', 'math/mathjax.js'];
  run('scripts/bundle-dist.mjs', dir, ...options);
  run('scripts/minify-dist.mjs', dir, '--dts-only');
}
if (values.verify) {
  if (readFileSync(receipt, 'utf8') !== await inventory()) throw new Error('files changed since the native build');
} else if (native) {
  writeFileSync(receipt, await inventory());
}
