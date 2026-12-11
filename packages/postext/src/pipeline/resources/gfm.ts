// GitHub-flavoured Markdown (#1950), as the package exports it: the
// resources a text's pipe tables and images make, and the text rewritten
// in Postext's own Markdown.
export { gfmContent, withGfmResources, imageResourceFor } from './gfmResources.js';
export { normalizeGfm, type NormalizedGfm } from './gfmNormalize.js';
export { UNNUMBERED_RESOURCE_TYPE_ID } from '../../defaults/resources/resourceTypes.js';
