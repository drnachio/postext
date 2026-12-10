import { describe, expect, it } from 'vitest';
// @ts-expect-error Vite's `?raw` import, with no types
import PACKAGE_JSON from '../package.json?raw';
import { SANDBOX_VERSION } from './version.js';
import { PACKAGED_GUIDE_BUNDLE_URL } from './presets/builtin.js';

describe('SANDBOX_VERSION', () => {
  it('matches package.json (scripts/version.mjs writes it on build)', () => {
    expect(SANDBOX_VERSION).toBe((JSON.parse(PACKAGE_JSON as string) as { version: string }).version);
  });

  it('pins the packaged guide on the CDN to this release', () => {
    expect(PACKAGED_GUIDE_BUNDLE_URL).toBe(`https://cdn.jsdelivr.net/npm/postext-sandbox@${SANDBOX_VERSION}/assets/postext-guide.postext`);
  });
});
