// These suites exercise the two-engine source checkout even when Vitest is
// run against dist from a native packaging rehearsal. The installed case
// is exercised separately in packagedEngine.test.ts.
import { vi } from 'vitest';

vi.mock('postext/worker', async original => ({
  ...await original<object>(),
  packagedLayoutId: undefined,
  packagedLayoutModule: async () => undefined,
}));
