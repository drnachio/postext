// Design text and body text ask the same worker to classify and compose
// a paragraph. The painter converts its segments to design runs afterwards.
import { readyLanguageSession } from '../session/language.js';
import { measuringVertically } from '../measure/vertical.js';

export { measureRichBlock as composeCjkParagraph } from '../measure/rich/measure.js';

export function composesAsCjk(text: string): boolean {
  return readyLanguageSession().usesCjkCells(text, measuringVertically());
}
