// The room a box takes across from what it holds (#2206): what
// `layoutCallout` subtracts from the width it is given to find the width of
// its content, written once for the code that sizes content before the
// layout (the drawn parts of exercises).
import type { ResolvedCalloutStyleConfig } from '../../../types.js';
import { dimensionToPx } from '../../../units.js';
import { iconPresent } from './icons.js';

/**
 * The width a box of `style` takes from the width it is given, pixels, `em`
 * its text's size (the box's own body size): the marker column outside it,
 * the side padding, a stripe down either side and the icon's column (an
 * icon neither on a corner nor over a side stripe), as `layoutCallout`
 * counts them. `border` adds the frame's line on both sides: content sized
 * ahead of the layout keeps clear of it.
 */
export function calloutAcrossInsetPx(style: ResolvedCalloutStyleConfig, dpi: number, em: number, border = false): number {
  const px = (d: Parameters<typeof dimensionToPx>[0]): number => dimensionToPx(d, dpi, em);
  const marker = iconPresent(style.marker)
    ? px(style.marker.size) + (style.marker.rule.enabled ? px(style.marker.rule.width) : 0) + px(style.marker.gap)
    : 0;
  const sideStripe = style.stripe.enabled && style.stripe.side !== 'top';
  const stripe = sideStripe ? px(style.stripe.width) : 0;
  const iconOn = iconPresent(style.icon);
  const iconSize = iconOn ? px(style.icon.size) : 0;
  const iconBoxW = iconOn && style.icon.width ? Math.max(iconSize, px(style.icon.width)) : iconSize;
  const icon = iconOn && !sideStripe && style.icon.position !== 'corner' ? iconBoxW + px(style.titleStyle.gap) : 0;
  const frame = border && style.border.enabled ? 2 * px(style.border.width) : 0;
  const total = marker + stripe + icon + px(style.padding.left) + px(style.padding.right) + frame;
  return Number.isFinite(total) && total > 0 ? total : 0;
}
