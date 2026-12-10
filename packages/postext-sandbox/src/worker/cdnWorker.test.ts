import { describe, expect, it } from 'vitest';
import { cdnWorkerEntryUrl } from './cdnWorker.js';

describe('cdnWorkerEntryUrl (postext-sandbox)', () => {
  it('names the package worker entry of an esm.sh build on another origin', () => {
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-sandbox@0.1.0/es2022/postext-sandbox.mjs', 'https://cdpn.io', 'layout'))
      .toBe('https://esm.sh/postext-sandbox@0.1.0/worker/layout');
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-sandbox@0.1.0/X-ZHBvc3RleHRAMS4xNS4w/es2022/postext-sandbox.mjs', 'https://cdpn.io', 'pdfjs'))
      .toBe('https://esm.sh/postext-sandbox@0.1.0/worker/pdfjs');
    expect(cdnWorkerEntryUrl('https://esm.sh/*postext-sandbox@0.1.0/es2022/postext-sandbox.mjs', undefined, 'find'))
      .toBe('https://esm.sh/postext-sandbox@0.1.0/worker/find');
  });

  it('leaves bundled, same-origin and other packages to the bundler expression', () => {
    expect(cdnWorkerEntryUrl('https://app.example/assets/index-abc.js', 'https://app.example', 'layout')).toBeNull();
    expect(cdnWorkerEntryUrl('file:///repo/node_modules/postext-sandbox/dist/worker/cdnWorker.js', undefined, 'layout')).toBeNull();
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.117.1/es2022/postext.mjs', 'https://cdpn.io', 'layout')).toBeNull();
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-sandbox@0.1.0/es2022/postext-sandbox.mjs', 'https://esm.sh', 'compile')).toBeNull();
  });
});
