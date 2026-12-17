import type { SandboxToolHost } from '../host.js';
import type { WebMcpTool } from '../modelContext.js';
import { createInternalHandlers } from './v2/dispatch.js';
import { readOnlyTools } from './v2/readTools.js';
import { coreEditTools } from './v2/editTools.js';
import { domainEditTools } from './v2/domainTools.js';
import { destructiveTools } from './v2/destructiveTools.js';

/** Every WebMCP tool the Sandbox registers (27 consolidated v2 tools across
 *  3 strict safety tiers: 9 read-only, 16 reversible/safe mutating, 2 consequential). */
export function createSandboxTools(host: SandboxToolHost): WebMcpTool[] {
  const handlers = createInternalHandlers(host);
  return [
    ...readOnlyTools(host, handlers),
    ...coreEditTools(host, handlers),
    ...domainEditTools(host, handlers),
    ...destructiveTools(host, handlers),
  ];
}
