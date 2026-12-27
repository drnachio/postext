// Laid-out lines back to running text: the segments of each line become
// inline items (formatting and links kept, justification and tracking
// dropped) and the lines of a paragraph are joined again — with a space
// where the line broke at one, with nothing after a hyphen the break added
// (which goes) or one the text carries (which stays), and with nothing
// between Chinese, Japanese or Thai characters, which break without spaces.

export { fontPx, idOf, xmlText, xmlAttr, round } from './inline/text.js';
export type { InlineContext } from './inline/context.js';
export { dotsClasses, wrapFormat, formatKey } from './inline/format.js';
export { linkKey } from './inline/links.js';
export { tcyRuns } from './inline/cjk.js';
export { mathSvg } from './inline/raw.js';
export { lineItems } from './inline/lineItems.js';
export { type TextSink, appendLine, appendLines } from './inline/join.js';
export { insertInitial, plainText, bridgeLinks } from './inline/items.js';
