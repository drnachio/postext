/* eslint-disable @typescript-eslint/ban-ts-comment -- Node built-ins: the package compiles without @types/node */
// @ts-nocheck
/* #2428: the books of the site follow the configuration schema. Every
   showcase preset (apps/web/public/presets) in each of its languages, the
   guide and every Cookbook bundle is read as the engine reads it (migrated
   to today's configVersion, the language's layer merged) and validated.
   What the schema refuses in them is listed in configSchemaKnown.ts: values
   the engine ignores or reads otherwise than the types say. A new one fails
   here, and so does an entry once its book no longer has it. */
import { describe, it, expect } from 'vitest';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, relative } from 'node:path';
import { CONFIG_SCHEMA } from '../../schema/index.js';
import { openBundle, readBundle } from '../../bundle/index.js';
import type { BundleManifest } from '../../bundle/index.js';
import { KNOWN_DEPARTURES } from './configSchemaKnown.js';

const PUBLIC = join(__dirname, '../../../../../apps/web/public');
const require = createRequire(join(__dirname, '../../../package.json'));
interface SchemaError { instancePath: string; keyword: string; params: Record<string, unknown>; data?: unknown }
const Ajv2020 = require('ajv/dist/2020').default as new (o: object) => { compile: (s: object) => ((d: unknown) => boolean) & { errors?: SchemaError[] | null } };
const validate = new Ajv2020({ allErrors: true, strict: false, verbose: true }).compile(CONFIG_SCHEMA);

/** What the schema refuses in `config`, one line per place: a list's
 *  position is `#`, the HTML viewer's overrides count as the book's own
 *  settings, and the errors of the kinds of a design element that it is
 *  not (`kind` const, their required fields and keys) are left out. */
function departures(config: unknown): string[] {
  if (validate(config)) return [];
  const out = new Set<string>();
  for (const e of validate.errors ?? []) {
    if (e.keyword === 'anyOf' || e.keyword === 'const' || e.keyword === 'required') continue;
    if (e.keyword === 'additionalProperties' && e.data && typeof e.data === 'object' && 'kind' in e.data) continue;
    const path = e.instancePath.replace(/^\/htmlViewer\/overrides/, '').replace(/\/\d+/g, '/#');
    out.add(e.keyword === 'additionalProperties' ? `${path}/${String(e.params.additionalProperty)} unknown` : `${path} ${e.keyword}`);
  }
  // Nothing left of a union every branch refused: name the place.
  if (out.size === 0) for (const e of validate.errors ?? []) out.add(`${e.instancePath.replace(/\/\d+/g, '/#')} ${e.keyword}`);
  return [...out];
}

function bundles(dir: string, found: string[] = []): string[] {
  if (!existsSync(dir)) return found;
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) bundles(path, found);
    else if (name.endsWith('.postext')) found.push(path);
  }
  return found;
}

describe('the site\'s books follow the configuration schema (#2428)', () => {
  it('every showcase preset, the guide and every Cookbook bundle', async () => {
    const found = new Map<string, Set<string>>();
    const note = (book: string, lines: string[]) => {
      for (const line of lines) {
        if (!found.has(book)) found.set(book, new Set());
        found.get(book)!.add(line);
      }
    };
    let read = 0;
    const presets = join(PUBLIC, 'presets');
    for (const id of existsSync(presets) ? readdirSync(presets) : []) {
      const dir = join(presets, id);
      if (!existsSync(join(dir, 'preset.json'))) continue;
      const manifest = JSON.parse(readFileSync(join(dir, 'preset.json'), 'utf8')) as BundleManifest;
      for (const locale of manifest.locales ?? [manifest.locale]) {
        const book = await readBundle(manifest, async (p) => new Uint8Array(readFileSync(join(dir, p))).buffer, { ...(locale ? { locale } : {}) });
        note(`presets/${id}`, departures(book.config));
        read++;
      }
    }
    for (const file of bundles(PUBLIC)) {
      const book = await openBundle(new Uint8Array(readFileSync(file)));
      // One entry per book: the Cookbook keeps one bundle per language.
      const rel = relative(PUBLIC, file).split('/');
      note(rel[0] === 'cookbook' ? rel.slice(0, 2).join('/') : rel.join('/').replace(/\.postext$/, ''), departures(book.config));
      read++;
    }
    expect(read).toBeGreaterThan(10);
    const seen = Object.fromEntries([...found].sort(([a], [b]) => a.localeCompare(b)).map(([book, lines]) => [book, [...lines].sort()]));
    const known = Object.fromEntries(Object.entries(KNOWN_DEPARTURES).filter(([book]) => existsSync(join(PUBLIC, book)) || existsSync(join(PUBLIC, `${book}.postext`))).map(([book, lines]) => [book, [...lines].sort()]));
    expect(seen).toEqual(known);
  }, 300_000);
});
