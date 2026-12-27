// Coordinates, addresses and values that every part of the session protocol shares.

export type Point = readonly [x: number, y: number];
export type Rect = readonly [x: number, y: number, width: number, height: number];
export type Block = readonly [chapter: number, block: number];
export type Color = readonly [red: number, green: number, blue: number, alpha: number];
export type Offset = { utf8: number; utf16: number };
export type Position = {chapter: number} & ({ utf8: number } | { utf16: number });
export type SourceRange = { chapter: number; start: Offset; end: Offset };
export type Affinity = 'upstream' | 'downstream';
export type Writing = 'horizontal-tb' | 'vertical-rl' | 'vertical-lr';
export type Format = 'pdf' | 'html' | 'html-flow' | 'epub' | 'epub-fixed' | 'svg' | 'png' | 'jpeg' | 'webp' | 'scorm' | 'brf' | 'pef' | 'jats' | 'bits' | 'docx' | 'docx-semantic' | 'docx-facsimile' | 'idml';
