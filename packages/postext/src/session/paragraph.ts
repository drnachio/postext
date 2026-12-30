import type { InlineSpan } from '../parse/index.js';
import type { MeasureBlockOptions } from '../measure/types.js';

export interface ParagraphFace {
  families: readonly string[];
  px: number;
  weight?: number;
  italic?: boolean;
}

/** One isolated measurement. Widths include the indent and exclude any
 *  end inset. The final entry in each array applies to all later lines.
 *  Text is already parsed. All distances use the same units as `font.px`. */
export type ParagraphRequest = ({ text: string } | { spans: readonly InlineSpan[] }) & {
  font: ParagraphFace & {
    boldWeight?: number;
    /** Strong, emphasis, then both. A null slot inherits the main family. */
    variants?: readonly [ParagraphFace | null, ParagraphFace | null, ParagraphFace | null];
  };
  widths: readonly number[];
  indents?: readonly number[];
  lineHeight: number;
  options?: MeasureBlockOptions;
  language?: string;
  dictionary?: string | null;
  hostShaping?: boolean;
  scriptContext?: boolean;
  slashBreaks?: boolean;
  region?: string;
  uprightDigits?: number;
  bundledFallbacks?: boolean;
};
