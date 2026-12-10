import { describe, expect, it } from 'vitest';
import { cdnWorkerEntryUrl } from '../worker/entryUrl.js';

describe('cdnWorkerEntryUrl (postext-pdf)', () => {
  it('finds the worker entry of an esm.sh build on another origin', () => {
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-pdf@1.117.1/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext-pdf@1.117.1/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-pdf@1.117.1/X-ZHBvc3RleHRAMS4xNS4w/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext-pdf@1.117.1/worker/entry');
    expect(cdnWorkerEntryUrl('https://esm.sh/*postext-pdf@1.117.1/es2022/worker.mjs', 'https://app.example'))
      .toBe('https://esm.sh/postext-pdf@1.117.1/worker/entry');
  });

  it('leaves bundled, same-origin and other packages to the default', () => {
    expect(cdnWorkerEntryUrl('https://esm.sh/postext@1.117.1/es2022/worker.mjs', 'https://app.example')).toBeNull();
    expect(cdnWorkerEntryUrl('https://esm.sh/my-postext-pdf@1.0.0/es2022/worker.mjs', 'https://app.example')).toBeNull();
    expect(cdnWorkerEntryUrl('file:///repo/node_modules/postext-pdf/dist/worker/client.js', 'https://app.example')).toBeNull();
    expect(cdnWorkerEntryUrl('https://esm.sh/postext-pdf@1.117.1/es2022/worker.mjs', 'https://esm.sh')).toBeNull();
  });
});
