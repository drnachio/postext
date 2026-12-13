// Whether the Formula reading tab is on screen (#1978): while it is, a
// formula picked on a page stays in it to be read, instead of taking the
// selection to the editor or to another settings section.

import type { VDTDocument } from 'postext';
import type { PageSelection } from '../../../../selection/pageSelection.js';
import { formulaOfSelection } from './formulaAt.js';

let open = 0;

/** The tab mounts: returns its unmount. */
export function holdFormulaReading(): () => void {
  open++;
  return () => { open = Math.max(0, open - 1); };
}

/** Whether a selection made on a page stays with the Formula reading tab:
 *  the tab is on screen and the selection picked a formula. */
export function formulaReadingHolds(doc: VDTDocument, sel: PageSelection): boolean {
  return open > 0 && sel.origin === 'page' && formulaOfSelection(doc, sel) !== null;
}
