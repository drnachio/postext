// The fixture article validated against the official JATS DTDs (#1964)
// with xmllint, in every tag set and both versions. The DTDs (public
// domain, from the NLM) are fetched once into node_modules/.cache; the
// test is skipped without xmllint or without the network.

import { describe, expect, it } from 'vitest';
import { unzipSync } from '../../util/compress.js';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as fs from 'node:fs';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as cp from 'node:child_process';
import type { JatsTagSet, JatsVersion } from '../types.js';
import { writeArticle } from './write.js';

const { existsSync, mkdirSync, writeFileSync } = fs as {
  existsSync: (p: string) => boolean;
  mkdirSync: (p: string, o: { recursive: true }) => void;
  writeFileSync: (p: string, d: string | Uint8Array) => void;
};
const { spawnSync } = cp as { spawnSync: (cmd: string, args: string[], o: { encoding: 'utf8' }) => { status: number | null; stderr: string; error?: Error } };

const CACHE = new URL('../../../node_modules/.cache/jats-dtd/', import.meta.url).pathname;
const DIR: Record<JatsTagSet, { url: string; zip: string; main: string }> = {
  publishing: { url: 'publishing', zip: 'JATS-Publishing-{V}-MathML3-DTD', main: 'JATS-journalpublishing{v}-mathml3.dtd' },
  archiving: { url: 'archiving', zip: 'JATS-Archiving-{V}-MathML3-DTD', main: 'JATS-archivearticle{v}-mathml3.dtd' },
  authoring: { url: 'articleauthoring', zip: 'JATS-Authoring-{V}-MathML3-DTD', main: 'JATS-articleauthoring{v}-mathml3.dtd' },
};

const hasXmllint = spawnSync('xmllint', ['--version'], { encoding: 'utf8' }).status === 0;

/** The DTD's main file, fetched and unpacked once; undefined offline. */
async function dtd(tagSet: JatsTagSet, version: JatsVersion): Promise<string | undefined> {
  const d = DIR[tagSet];
  const V = version.replace('.', '-');
  const zip = d.zip.replace('{V}', V);
  const main = `${CACHE}${zip}/${d.main.replace('{v}', V)}`;
  if (existsSync(main)) return main;
  try {
    const res = await fetch(`https://public.nlm.nih.gov/projects/jats/${d.url}/${version}/${zip}.zip`);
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

const CASES: { tagSet: JatsTagSet; version: JatsVersion; profile?: 'pmc' | 'scielo' }[] = [
  { tagSet: 'publishing', version: '1.4' },
  { tagSet: 'publishing', version: '1.4', profile: 'pmc' },
  { tagSet: 'publishing', version: '1.4', profile: 'scielo' },
  { tagSet: 'archiving', version: '1.4' },
  { tagSet: 'authoring', version: '1.4' },
  { tagSet: 'publishing', version: '1.3' },
];

describe.skipIf(!hasXmllint)('JATS DTD validation (xmllint)', () => {
  for (const c of CASES) {
    it(`validates ${c.tagSet} ${c.version}${c.profile ? ` (${c.profile})` : ''}`, async (t) => {
      const file = await dtd(c.tagSet, c.version);
      if (!file) return t.skip();
      const r = await writeArticle({ tagSet: c.tagSet, version: c.version, ...(c.profile ? { profile: c.profile } : {}) });
      const xml = `${CACHE}article-${c.tagSet}-${c.version}-${c.profile ?? 'none'}.xml`;
      writeFileSync(xml, r.xml);
      const out = spawnSync('xmllint', ['--noout', '--nonet', '--dtdvalid', file, xml], { encoding: 'utf8' });
      // The DOCTYPE's own URL is not fetched (--nonet): that warning only.
      const errors = out.stderr.split('\n').filter((l) => /error/i.test(l));
      expect(errors).toEqual([]);
      expect(out.status).toBe(0);
    }, 60_000);
  }
});
