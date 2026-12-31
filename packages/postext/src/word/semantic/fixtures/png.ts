// A full, decodable image. A PNG signature alone cannot double as
// the fallback a host sends to a writer that verifies its dimensions.
// @ts-expect-error -- Node built-in, compiled without @types/node.
import { readFileSync } from 'node:fs';
export const PNG = new Uint8Array(readFileSync(new URL('../../../__tests__/raster/fixtures/src.png', import.meta.url)));
