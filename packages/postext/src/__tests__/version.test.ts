import { describe, expect, it } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { POSTEXT_VERSION } from '../index.js';

const readFileSync = readFile as (path: URL, encoding: 'utf8') => string;

describe('POSTEXT_VERSION', () => {
  it('matches package.json (scripts/version.mjs writes it on build)', () => {
    const pkg = JSON.parse(readFileSync(new URL('../../package.json', import.meta.url), 'utf8')) as { version: string };
    expect(POSTEXT_VERSION).toBe(pkg.version);
  });
});
