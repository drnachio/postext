// Share the optional score renderer between layout and editable Word.
import { renderForSession } from '../music/engine.js';
import type { NativeSession } from './index.js';
import type { ScoreFormat, ScoreRenderOptions } from '../music/types.js';

/** A score that waits for its notes, as the session describes it. */
export interface WantedScore {
  format: ScoreFormat;
  source: string;
  width: number;
  staffSize: number;
  musicFont: ScoreRenderOptions['font'];
  textFont: string;
  spacing: number;
  barNumbers: ScoreRenderOptions['barNumbers'];
}

/** The systems of `score`, or nothing when its notation does not load: it
 *  keeps its blank room. */
export function engraved(session: NativeSession, score: WantedScore): object[] {
  const { format, source, width, staffSize } = score;
  const render = renderForSession(session, source, format, width, {
    staffSizePx: staffSize, font: score.musicFont, textFont: score.textFont, spacing: score.spacing, barNumbers: score.barNumbers,
    // Each system is a picture of its own: the layout puts them apart.
    systemSpacing: 0,
  });
  if (render.systems.length === 0) return [];
  const systems = render.systems.map((s) => ({ width: s.widthPx, height: s.heightPx, svg: s.svg }));
  return [{ format, source, width, staffSize, systems, title: render.title, composer: render.composer }];
}
