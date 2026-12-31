// A score host supplies one system. The native layout and editable Word
// need the finished picture. A standalone caller may also draw the items.
import type { NativeSession } from '../session/index.js';
import type { ScoreItem, ScoreRenderOptions, ScoreSystem } from './types.js';

export interface Drawing {
  system: ScoreSystem;
  left: number;
}

interface Drawn {
  height: number;
  svg: string;
  left: number;
  items?: ScoreItem[];
}

const encode = new TextEncoder();

export function readSystem(
  session: NativeSession,
  svg: string,
  options: ScoreRenderOptions,
  width: number,
  items: boolean,
): Drawing | null {
  const textFont = options.textFont || 'Times New Roman, serif';
  const picture = session.request<Drawn | null>('scoreSystem', {
    width, textFont, numbered: options.barNumbers !== 'none', items,
  }, encode.encode(svg));
  if (!picture) return null;
  return {
    left: picture.left,
    system: { widthPx: width, heightPx: picture.height, items: picture.items ?? [], svg: picture.svg, textFont },
  };
}
