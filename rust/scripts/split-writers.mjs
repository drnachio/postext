// Make two parts of one linked Rust program. Binaryen links calls in
// the second part through the first instance's table, memory and globals.
// The editor therefore keeps its document, revision, font cache and VDT.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const features = [
  '--enable-bulk-memory', '--enable-mutable-globals', '--enable-reference-types',
  '--enable-multivalue', '--enable-sign-ext', '--enable-nontrapping-float-to-int',
];

// Preserve the writer boundary and the link names. Fold duplicates in
// each half only after wasm-split has assigned all indirect targets.
const passes = ['--duplicate-function-elimination', '--code-folding', '--remove-unused-module-elements'];

// A function can move only if every path to it goes through output::export.
// Keep indirect targets in the first module even if only writers call them
// directly. Any table call in layout could reach them.
export function writerFunctions(dot) {
  const edges = new Map(), incoming = new Set(), roots = new Set();
  for (const line of dot.split('\n')) {
    if (!line.startsWith('  "')) continue;
    const edge = /^  "([^"]+)" -> "([^"]+)"/.exec(line);
    if (edge) {
      const [, from, to] = edge;
      if (!edges.has(from)) edges.set(from, new Set());
      edges.get(from).add(to);
      incoming.add(to);
      continue;
    }
    const node = /^  "([^"]+)" \[style="filled(, rounded)?"(?:, fillcolor="(\w+)")?\];$/.exec(line);
    if (!node) throw new Error(`unexpected Binaryen call graph entry: ${line.slice(0, 120)}`);
    const [, name, indirect, color] = node;
    if (!edges.has(name)) edges.set(name, new Set());
    if (indirect || color === 'gray' || color === 'turquoise') roots.add(name);
  }
  const names = [...edges.keys()];
  const gates = names.filter(name => /15postext_session6output6export$/.test(name));
  if (gates.length !== 1 || roots.has(gates[0]) || !incoming.has(gates[0])) {
    throw new Error('expected one internal entry to session::output::export');
  }
  for (const name of names) if (!incoming.has(name)) roots.add(name);
  function visit(work, barrier) {
    const seen = new Set();
    while (work.length) {
      const name = work.pop();
      if (seen.has(name) || name === barrier) continue;
      seen.add(name);
      const next = edges.get(name);
      if (!next) throw new Error(`missing call graph entry: ${name}`);
      for (const target of next) work.push(target);
    }
    return seen;
  }
  const kept = visit([...roots], gates[0]);
  const writers = [...visit(gates.slice())].filter(name => !kept.has(name));
  if (writers.length < 2) throw new Error('empty writer module');
  return writers.sort();
}

export function splitWriters(bytes) {
  const dir = mkdtempSync(join(tmpdir(), 'postext-writers-'));
  try {
    for (const tool of ['wasm-opt', 'wasm-split']) {
      const version = execFileSync(tool, ['--version'], { encoding: 'utf8' });
      if (!/\bversion 133\b/.test(version)) throw new Error(`expected Binaryen 133, got ${version.trim()}`);
    }
    const source = join(dir, 'linked.wasm'), list = join(dir, 'writers.txt');
    const base = join(dir, 'engine.wasm'), extra = join(dir, 'writers.wasm');
    writeFileSync(source, bytes);
    const dot = execFileSync('wasm-opt', [source, ...features, '--print-call-graph'],
      { maxBuffer: 128 * 1024 * 1024, encoding: 'utf8' });
    const functions = writerFunctions(dot);
    const names = functions.join('\n') + '\n';
    writeFileSync(list, names);
    // Mismatched cached parts must fail to link *before* any table is
    // changed. Give the imports and matching exports a build-specific name.
    const id = createHash('sha256').update(bytes).update(names).update(JSON.stringify(passes)).digest('hex').slice(0, 16);
    execFileSync('wasm-split', [source, ...features, '--no-placeholders', '--split-funcs', '@' + list,
      '--export-prefix', `px_${id}_`, '-o1', base, '-o2', extra], { stdio: 'inherit' });
    function optimize(file) {
      const result = file + '.opt';
      execFileSync('wasm-opt', [file, ...features, ...passes, '-o', result], { stdio: 'inherit' });
      return readFileSync(result);
    }
    const primary = optimize(base), secondary = optimize(extra);
    const first = new WebAssembly.Module(primary);
    const other = new WebAssembly.Module(secondary);
    const api = new WebAssembly.Instance(first).exports;
    const imports = WebAssembly.Module.imports(other);
    if (WebAssembly.Module.imports(first).length || typeof api.px_writers_linked !== 'function'
        || !imports.some(i => i.kind === 'table' && i.name.startsWith(`px_${id}_`))
        || !imports.some(i => i.kind === 'memory')
        || imports.some(i => i.module !== 'primary' || !(i.name in api))) {
      throw new Error('invalid web writer split');
    }
    new WebAssembly.Instance(other, { primary: api });
    return { primary, secondary, id, functions: functions.length };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
