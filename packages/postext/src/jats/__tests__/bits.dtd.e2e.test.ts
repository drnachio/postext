// The fixture book validated against the official BITS DTDs (#2005) with
// xmllint, in both versions. The DTDs (public domain, from the NLM) are
// fetched once into node_modules/.cache; the test is skipped without
// xmllint or without the network.

import { describe, expect, it } from 'vitest';
import { unzipSync } from '../../util/compress.js';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as fs from 'node:fs';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as cp from 'node:child_process';
import type { BitsVersion } from '../bits/types.js';
import { writeBook } from './writeBook.js';

const { existsSync, mkdirSync, writeFileSync } = fs as {
  existsSync: (p: string) => boolean;
  mkdirSync: (p: string, o: { recursive: true }) => void;
  writeFileSync: (p: string, d: string | Uint8Array) => void;
};
const { spawnSync } = cp as { spawnSync: (cmd: string, args: string[], o: { encoding: 'utf8' }) => { status: number | null; stderr: string } };

const CACHE = new URL('../../../node_modules/.cache/bits-dtd/', import.meta.url).pathname;
const hasXmllint = spawnSync('xmllint', ['--version'], { encoding: 'utf8' }).status === 0;

/** The DTD's main file, fetched and unpacked once; undefined offline. */
async function dtd(version: BitsVersion): Promise<string | undefined> {
  const v = version.replace('.', '-');
  const zip = `BITS-${v}-DTD`;
  const main = `${CACHE}${zip}/BITS-book${v}.dtd`;
  if (existsSync(main)) return main;
  try {
    const res = await fetch(`https://public.nlm.nih.gov/projects/jats/extensions/bits/${version}/${zip}.zip`);
    if (!res.ok) return undefined;
    const files = unzipSync(new Uint8Array(await res.arrayBuffer()));
    for (const [path, bytes] of Object.entries(files)) {
      if (path.endsWith('/') || path.startsWith('__MACOSX')) continue;
      const out = `${CACHE}${path.startsWith(`${zip}/`) ? path : `${zip}/${path}`}`;
      mkdirSync(out.slice(0, out.lastIndexOf('/')), { recursive: true });
      writeFileSync(out, bytes);
    }
    return existsSync(main) ? main : undefined;
  } catch {
    return undefined;
  }
}

describe.skipIf(!hasXmllint)('BITS DTD validation (xmllint)', () => {
  for (const version of ['2.2', '2.1'] as BitsVersion[]) {
    it(`validates BITS ${version}`, async (t) => {
      const file = await dtd(version);
      if (!file) return t.skip();
      const r = await writeBook({ version });
      const xml = `${CACHE}book-${version}.xml`;
      writeFileSync(xml, r.xml);
      const out = spawnSync('xmllint', ['--noout', '--nonet', '--dtdvalid', file, xml], { encoding: 'utf8' });
      // The DOCTYPE's own URL is not fetched (--nonet): that warning only.
      const errors = out.stderr.split('\n').filter((l) => /error/i.test(l));
      expect(errors).toEqual([]);
      expect(out.status).toBe(0);
    }, 60_000);
  }
});
