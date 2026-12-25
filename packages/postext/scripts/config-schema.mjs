#!/usr/bin/env node
// The JSON Schema of a Postext configuration (#2428), generated from the
// TypeScript types the engine reads (`PostextConfig` in src/types/config.ts),
// so the schema and the engine cannot drift apart.
//
//   node scripts/config-schema.mjs [--check]
//
// Writes the schema (JSON Schema draft 2020-12, stamped with the bundle
// format's configVersion) to:
//   src/schema/configSchema.generated.ts            what `postext/schema` exports
//   apps/web/public/schemas/postext-config.schema.json      postext.dev, the latest
//   apps/web/public/schemas/postext-config.v<N>.schema.json postext.dev, this configVersion
//   rust/crates/engine/data/config-schema.json              the native engine
// --check writes nothing and exits 1 when a file differs from what the types
// give (the test src/__tests__/schema/configSchema.test.ts does the same).
//
// Every interface and type alias becomes a definition under `$defs`, with the
// JSDoc of each field as its description; unions of words become `enum`s,
// lengths and colours keep their object shape, lists their item type. An
// object takes no key its type does not name (`additionalProperties: false`),
// as the engine's unknownConfigKey check reads it.
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const PKG = join(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = join(PKG, '..', '..');
const require = createRequire(join(PKG, 'package.json'));
const ts = require('typescript');

export const SCHEMA_BASE = 'https://postext.dev/schemas/';
const TS_OUT = join(PKG, 'src/schema/configSchema.generated.ts');
const WEB_DIR = join(ROOT, 'apps/web/public/schemas');
const NATIVE_OUT = join(ROOT, 'rust/crates/engine/data/config-schema.json');

/** The bundle format's configVersion, read from its source. */
export function configVersion() {
  const text = readFileSync(join(PKG, 'src/bundle/configVersion/rules.ts'), 'utf8');
  const match = /export const CONFIG_VERSION = (\d+);/.exec(text);
  if (!match) throw new Error('CONFIG_VERSION not found in src/bundle/configVersion/rules.ts');
  return Number(match[1]);
}

const docOf = (checker, symbol) => {
  if (!symbol) return {};
  const text = ts.displayPartsToString(symbol.getDocumentationComment(checker)).replace(/\r/g, '').trim();
  const tags = symbol.getJsDocTags(checker);
  const out = {};
  if (text) out.description = text;
  if (tags.some((t) => t.name === 'deprecated')) out.deprecated = true;
  return out;
};

/** Types whose members only make sense together. */
const WHOLE_VALUES = new Set(['Dimension', 'ColorValue', 'GradientStop']);

const isFunctionType = (type) => type.getCallSignatures().length > 0 && type.getProperties().length === 0;

/** The schema of `PostextConfig`, as an object. */
export function generateConfigSchema() {
  const entry = join(PKG, 'src/types/config.ts');
  const program = ts.createProgram([entry], {
    target: ts.ScriptTarget.ES2022,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
    strict: true,
    exactOptionalPropertyTypes: false,
    noEmit: true,
    skipLibCheck: true,
    lib: ['lib.es2022.d.ts', 'lib.dom.d.ts'],
  });
  const checker = program.getTypeChecker();
  const source = program.getSourceFile(entry);
  let root;
  ts.forEachChild(source, (node) => {
    if (ts.isInterfaceDeclaration(node) && node.name.text === 'PostextConfig') root = checker.getTypeAtLocation(node.name);
  });
  if (!root) throw new Error('PostextConfig not found');

  /** name -> schema */
  const defs = new Map();
  /** declaration symbol (or type) -> def name */
  const names = new Map();
  const taken = new Set();
  /** Anonymous types being walked: re-entered, they get a name. */
  const walking = new Map();

  const defName = (base) => {
    let name = base.replace(/[^A-Za-z0-9_]/g, '_');
    for (let n = 2; taken.has(name); n++) name = `${base}${n}`;
    taken.add(name);
    return name;
  };

  /** The name a type is defined under: an interface or a type alias of
   *  the engine (not an instantiated generic). */
  const namedKey = (type) => {
    if (type.aliasSymbol && !(type.aliasTypeArguments?.length)) return type.aliasSymbol;
    const sym = type.getSymbol();
    if (sym && (sym.flags & (ts.SymbolFlags.Interface | ts.SymbolFlags.Class)) && !(type.objectFlags & ts.ObjectFlags.Reference && type.typeArguments?.length)) return sym;
    return undefined;
  };

  const literalOf = (t) => {
    if (t.flags & ts.TypeFlags.StringLiteral) return t.value;
    if (t.flags & ts.TypeFlags.NumberLiteral) return t.value;
    return undefined;
  };

  function unionSchema(types) {
    const parts = types.filter((t) => !(t.flags & (ts.TypeFlags.Undefined | ts.TypeFlags.Void | ts.TypeFlags.Never)));
    const trues = parts.filter((t) => t.flags & ts.TypeFlags.BooleanLiteral);
    const rest = parts.filter((t) => !(t.flags & ts.TypeFlags.BooleanLiteral));
    const out = [];
    if (trues.length === 2) out.push({ type: 'boolean' });
    else for (const t of trues) out.push({ const: checker.typeToString(t) === 'true' });
    const literals = rest.filter((t) => literalOf(t) !== undefined).map(literalOf);
    const others = rest.filter((t) => literalOf(t) === undefined);
    if (literals.length === 1) out.push({ const: literals[0] });
    else if (literals.length > 1) out.push({ enum: literals });
    for (const t of others) out.push(schemaOf(t));
    // `'a' | 'b' | (string & {})`: any word, the named ones suggested.
    const plainString = out.findIndex((s) => s.type === 'string' && Object.keys(s).length === 1);
    if (plainString >= 0 && literals.length > 0 && literals.every((l) => typeof l === 'string')) {
      const i = out.findIndex((s) => s.enum || s.const !== undefined);
      const words = out[i].enum ?? [out[i].const];
      out.splice(Math.max(i, plainString), 1);
      out.splice(Math.min(i, plainString), 1, { type: 'string', examples: words });
    }
    if (out.length === 1) return out[0];
    // Merge plain primitive types into one `type` list.
    const simple = out.filter((s) => Object.keys(s).length === 1 && typeof s.type === 'string');
    if (simple.length === out.length) return { type: simple.map((s) => s.type) };
    return { anyOf: out };
  }

  function objectSchema(type, owner) {
    const properties = {};
    const required = [];
    for (const prop of checker.getPropertiesOfType(type)) {
      const name = prop.getName();
      if (name.startsWith('__')) continue;
      const decl = prop.valueDeclaration ?? prop.declarations?.[0];
      const propType = decl ? checker.getTypeOfSymbolAtLocation(prop, decl) : checker.getTypeOfSymbol(prop);
      const nonUndefined = propType.isUnion() ? propType.types.filter((t) => !(t.flags & ts.TypeFlags.Undefined)) : [propType];
      if (nonUndefined.length > 0 && nonUndefined.every(isFunctionType)) continue;
      const schema = schemaOf(propType);
      const doc = docOf(checker, prop);
      properties[name] = Object.keys(doc).length ? (schema.$ref ? { ...doc, $ref: schema.$ref } : { ...doc, ...schema }) : schema;
      // A stored configuration names only what departs from the defaults,
      // so a field the resolved type always has may be left out: only a
      // discriminator (a field of one literal value, `kind: 'text'`) and
      // the members of a whole value (a length, a colour) are required.
      if (!(prop.flags & ts.SymbolFlags.Optional) && (schema.const !== undefined || WHOLE_VALUES.has(owner))) required.push(name);
    }
    const out = { type: 'object' };
    if (Object.keys(properties).length) out.properties = properties;
    if (required.length) out.required = required;
    const index = checker.getIndexInfosOfType(type).find((i) => i.keyType.flags & (ts.TypeFlags.String | ts.TypeFlags.TemplateLiteral));
    out.additionalProperties = index ? schemaOf(index.type) : false;
    return out;
  }

  function bodyOf(type, owner) {
    const f = type.flags;
    if (f & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)) return {};
    if (f & ts.TypeFlags.Never) return false;
    if (f & ts.TypeFlags.Null) return { type: 'null' };
    if (f & ts.TypeFlags.StringLiteral) return { const: type.value };
    if (f & ts.TypeFlags.NumberLiteral) return { const: type.value };
    if (f & ts.TypeFlags.BooleanLiteral) return { const: checker.typeToString(type) === 'true' };
    if (f & (ts.TypeFlags.String | ts.TypeFlags.TemplateLiteral | ts.TypeFlags.StringMapping)) return { type: 'string' };
    if (f & ts.TypeFlags.Number) return { type: 'number' };
    if (f & ts.TypeFlags.Boolean) return { type: 'boolean' };
    if (f & ts.TypeFlags.Union) return unionSchema(type.types);
    if (f & ts.TypeFlags.Intersection) {
      // `string & {}` and other branded primitives.
      const prim = type.types.find((t) => t.flags & (ts.TypeFlags.String | ts.TypeFlags.Number | ts.TypeFlags.Boolean));
      if (prim) return bodyOf(prim);
      return objectSchema(type, owner);
    }
    if (checker.isTupleType(type)) {
      const items = checker.getTypeArguments(type).map(schemaOf);
      const fixed = type.target?.minLength ?? items.length;
      return { type: 'array', prefixItems: items, minItems: fixed, maxItems: items.length };
    }
    if (checker.isArrayType(type)) return { type: 'array', items: schemaOf(checker.getTypeArguments(type)[0]) };
    if (f & ts.TypeFlags.Object) {
      if (isFunctionType(type)) return {};
      const sym = type.getSymbol();
      // Binary data and DOM objects have no JSON form.
      if (sym && ['Uint8Array', 'ArrayBuffer', 'Blob', 'Date', 'Map', 'Set'].includes(sym.getName())) return {};
      return objectSchema(type, owner);
    }
    return {};
  }

  function schemaOf(type) {
    const key = namedKey(type);
    if (key) {
      let name = names.get(key);
      if (!name) {
        name = defName(key.getName());
        names.set(key, name);
        defs.set(name, null);
        const body = bodyOf(type, key.getName());
        const doc = docOf(checker, key);
        defs.set(name, typeof body === 'object' ? { ...doc, ...body } : body);
      }
      return { $ref: `#/$defs/${name}` };
    }
    // An anonymous object type met again inside itself (a generic that
    // nests itself) gets a name too.
    if (type.flags & ts.TypeFlags.Object && !checker.isArrayType(type) && !checker.isTupleType(type)) {
      const seen = walking.get(type);
      if (seen) {
        if (!seen.name) seen.name = defName(checker.typeToString(type).replace(/<.*$/, '') || 'Anonymous');
        return { $ref: `#/$defs/${seen.name}` };
      }
      const slot = { name: undefined };
      walking.set(type, slot);
      const body = bodyOf(type);
      walking.delete(type);
      if (slot.name) {
        defs.set(slot.name, body);
        return { $ref: `#/$defs/${slot.name}` };
      }
      return body;
    }
    return bodyOf(type);
  }

  const version = configVersion();
  const body = objectSchema(root);
  body.properties = {
    $schema: { type: 'string', description: 'The JSON Schema this file follows, for editors: https://postext.dev/schemas/postext-config.schema.json (or a configVersion\'s own, postext-config.v<N>.schema.json).' },
    ...body.properties,
  };
  const sortedDefs = Object.fromEntries([...defs.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  return {
    $schema: 'https://json-schema.org/draft/2020-12/schema',
    $id: `${SCHEMA_BASE}postext-config.v${version}.schema.json`,
    title: 'Postext configuration (PostextConfig)',
    description: `${docOf(checker, root.getSymbol()).description ?? ''} Generated from the engine's TypeScript types for configVersion ${version}: a preset.json's "config", a --config file, a design's settings. Every field is optional; \`postext config --effective\` prints what each comes to with the defaults filled in.`.trim(),
    'x-postext-configVersion': version,
    ...body,
    $defs: sortedDefs,
  };
}

/** The files the schema is written to, with their text. */
export function schemaFiles(schema = generateConfigSchema()) {
  const version = schema['x-postext-configVersion'];
  const latest = { ...schema, $id: `${SCHEMA_BASE}postext-config.schema.json` };
  const json = (o) => `${JSON.stringify(o, null, 2)}\n`;
  const ts = [
    '// Generated by scripts/config-schema.mjs from the configuration types (#2428): do not edit.',
    '// Run `node scripts/config-schema.mjs` in packages/postext after changing a config type.',
    '',
    `/** The configVersion the schema was generated for. */`,
    `export const CONFIG_SCHEMA_VERSION = ${version};`,
    '',
    '/** The JSON Schema (draft 2020-12) of a Postext configuration. */',
    `export const CONFIG_SCHEMA: Record<string, unknown> = JSON.parse(${JSON.stringify(JSON.stringify(schema))}) as Record<string, unknown>;`,
    '',
  ].join('\n');
  return {
    [TS_OUT]: ts,
    [NATIVE_OUT]: `${JSON.stringify(schema)}\n`,
    [join(WEB_DIR, 'postext-config.schema.json')]: json(latest),
    [join(WEB_DIR, `postext-config.v${version}.schema.json`)]: json(schema),
  };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const check = process.argv.includes('--check');
  const files = schemaFiles();
  let stale = 0;
  for (const [path, text] of Object.entries(files)) {
    let current = '';
    try { current = readFileSync(path, 'utf8'); } catch { /* new */ }
    if (current === text) continue;
    stale++;
    if (check) console.error(`${relative(ROOT, path)} is out of date: run node packages/postext/scripts/config-schema.mjs`);
    else {
      writeFileSync(path, text);
      console.log(`wrote ${relative(ROOT, path)}`);
    }
  }
  if (check && stale) process.exit(1);
}
