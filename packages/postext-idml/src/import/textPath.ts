// Pass the original handles, brackets and item transform to the engine.
// This synchronous adapter accepts a caller's already parsed IDML document.
// The sampler, shaping and cluster placement all live in Rust.
import type { FrameConfig } from 'postext';
import type { IdmlPageItem, IdmlStory } from '../model/document.js';
import { boxWidth, type Box, type Matrix } from '../model/geometry.js';
import type { Context } from './context.js';
import { pathData } from './design.js';
import { pt } from './values.js';

export function applyTextPath(
  ctx: Context, frame: FrameConfig, story: IdmlStory, item: IdmlPageItem, toPage: Matrix,
  box: Box, page: string, repeated: boolean,
): void {
  const props = item.textPaths.find((p) => p.story === story.self)?.props;
  if (!props) return;
  const contour = item.paths[0];
  const where = `page ${page}`;
  frame.overlap = 'allow';
  frame.height = 'auto';
  frame.width = pt(Math.max(1, boxWidth(box)));
  if (story.direction === 'rtl') frame.direction = 'rtl';
  const paragraph = story.paragraphs[0];
  if (!contour || item.paths.length !== 1 || contour.points.length < 2 || !paragraph || story.paragraphs.length !== 1 || story.orientation === 'vertical') {
    ctx.rep.add(repeated ? 'masterTextOnPath' : 'textOnPath', 'loss', 'A path needs one continuous contour and one horizontal paragraph. The story is set straight', where);
    return;
  }
  const [a, b, c, d, x, y] = toPage;
  const segment: NonNullable<FrameConfig['pathSegment']> = { transform: [a, b, c, d, x - box.left, y - box.top] };
  const start = Number(props.StartBracket);
  const end = Number(props.EndBracket);
  if (contour.open || start !== end) {
    if (Number.isFinite(start)) segment.start = start;
    if (Number.isFinite(end)) segment.end = end;
  }
  if (props.FlipPathEffect === 'Flipped') segment.reverse = true;
  const differs = (key: string, normal: string): boolean => props[key] !== undefined && props[key] !== normal;
  if (differs('PathEffect', 'RainbowPathEffect') || differs('TextAlignment', 'BaselineTextAlignment') ||
      differs('PathAlignment', 'CenterPathAlignment') || Number(props.PathSpacing ?? 0) !== 0) {
    ctx.rep.add('textPathAppearance', 'warning', 'Path effects and spacing use the baseline and tangent of the contour', where);
  }
  frame.path = pathData(item.paths, { left: 0, top: 0, bottom: 0, right: 0 });
  frame.pathUnit = 'pt';
  frame.pathSegment = segment;
  const mode = ctx.looks.of(paragraph).pf.justification;
  frame.pathAlign = mode === 'CenterAlign' || mode === 'CenterJustified' ? 'center'
    : mode === 'RightAlign' || mode === 'RightJustified' ? 'end' : 'start';
  if (mode === 'FullyJustified') frame.pathFit = 'tracking';
}
