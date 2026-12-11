// The warnings of comic pages (`:::page`, #553): their split, panels,
// lettering and frames (split out of types.ts to keep it under the size
// limit).

export type ComicWarningPayload =
  /** A comic page's `split` the grammar cannot read whole; `message` (from
   *  the engine, in English) says what is wrong. */
  | { kind: 'comicSplitSyntax'; message: string }
  /** The sizes of one list of a comic page's `split` add up past 100 %. */
  | { kind: 'comicSplitOverflow'; total: number }
  /** A comic page with more panels than its split has cells, or fewer. */
  | { kind: 'comicPanelCount'; panels: number; cells: number }
  /** Text in a comic page that is no script line (`key: text`), or sits
   *  before the first `::panel`: lettered as a caption. */
  | { kind: 'comicStrayText'; text: string }
  /** A script line names a balloon style no style defines. */
  | { kind: 'comicUnknownBalloonStyle'; style: string }
  /** A panel's `art` or `pop` names no picture resource. */
  | { kind: 'comicUnknownArt'; resourceId: string }
  /** A panel too narrow or flat to crop its picture without cutting into
   *  the safe area: the picture is letterboxed (found by the layout).
   *  `panel` is 0-based. */
  | { kind: 'comicPanelLetterbox'; resourceId: string; panel: number }
  /** A picture's speaker point lies outside its safe area. */
  | { kind: 'comicAnchorOutsideSafeArea'; resourceId: string; anchorId: string }
  /** A balloon the lettering could not place cleanly (found by the
   *  layout). `panel` / `panelIndex` are 0-based; the engine may send
   *  either. */
  | { kind: 'comicBalloonOverflow'; panel?: number; panelIndex?: number; reasons?: string[] }
  /** A speaker no picture marks and the cast does not list. */
  | { kind: 'comicUnknownSpeaker'; speaker: string }
  /** A panel's frame (#885) falls back: an unknown `box` style, a text
   *  panel's text clipped (found by the layout), or a text panel set in
   *  the flow (a strip, a spread, a vertical or right-to-left document).
   *  `panel` is 0-based, in source order. */
  | { kind: 'comicPanelFrame'; reason: 'unknownBox' | 'textOverflow' | 'strip' | 'spread' | 'flow'; panel: number; style?: string; overflowMm?: number };
