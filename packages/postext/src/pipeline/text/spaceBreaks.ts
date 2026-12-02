// Citation and operator breaks in the line breaker (#1519): what
// `bodyText.citationBreaks`, `operatorBreaks` and `wordTies: 'avoid'` hand it. Under
// `'allow'` and `'warn'` nothing, so the breaker does no extra work and the
// measurement cache keys stay as they were; nor under `'avoid'` with a
// penalty of 0, where such a break costs nothing.
import type { ResolvedBodyTextConfig } from '../../types.js';
import type { SpaceBreakCosts } from '../../knuthPlass/spaceBreaks.js';

type Rules = Pick<ResolvedBodyTextConfig, 'citationBreaks' | 'citationBreakPenalty' | 'operatorBreaks' | 'operatorBreakPenalty' | 'wordTies' | 'wordTiePenalty' | 'wordTieLanguage'>;

/** What the breaker charges for a break at those spaces, or undefined. */
export function spaceBreaking(body: Rules): SpaceBreakCosts | undefined {
  const citations = body.citationBreaks === 'avoid' ? body.citationBreakPenalty : 0;
  const operators = body.operatorBreaks === 'avoid' ? body.operatorBreakPenalty : 0;
  const ties = body.wordTies === 'avoid' && body.wordTieLanguage !== undefined ? body.wordTiePenalty : 0;
  if (citations <= 0 && operators <= 0 && ties <= 0) return undefined;
  return { citations, operators, ...(ties > 0 ? { ties, tieLanguage: body.wordTieLanguage! } : {}) };
}
