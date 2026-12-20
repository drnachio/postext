// The same gallery geometries with the labels nested in the primary
// frame of each card. See cells.mjs for the separate-piece version.
import { capture } from './spacing.mjs';
import { cases } from './cells.mjs';

export function run(p,src,assets) {
  capture(p,assets,cases(true),['below','three','nested']);
}
