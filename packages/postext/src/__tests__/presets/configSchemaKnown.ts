// What the configuration schema refuses in the site's books (#2428), book by
// book: values the engine ignores or reads otherwise than the types say (a
// paragraph style's `hyphenation` given as an object reads as on; a
// `tableStyle.bodyLineHeight` is no setting), and spellings the engine
// takes besides the typed ones (`'decimal'` for an ordered list, a group's
// `{ percent }` width). configSchemaBooks.test.ts keeps the list exact:
// fixing a book means taking its line out here.
export const KNOWN_DEPARTURES: Record<string, string[]> = {};
