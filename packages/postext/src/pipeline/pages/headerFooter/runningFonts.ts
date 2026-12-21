// Resolve the factory face before measuring a running title. Explicit
// book, section and template slots retain their own fonts (#2534).
import type { ResolvedDesignSlot, ResolvedDesignTextElement } from '../../../types.js';
import type { ResolvedConfig } from '../../../vdt.js';
import { type DesignPlaceholderContext, resolveDesignText } from '../../../design/placeholders.js';
import { defaultSources, skippedChar } from '../../../fonts/glyphFallback.js';
import { localeScript } from '../../../hyphenation/locale.js';
import type { HeaderFooterInputs } from './pass.js';

type Face = Pick<ResolvedDesignTextElement, 'fontFamily' | 'fontWeight'>;
export type RunningSlot = (slot: ResolvedDesignSlot, fields: DesignPlaceholderContext) => ResolvedDesignSlot;

export function runningSlots(resolved: ResolvedConfig, locale: string, inputs: HeaderFooterInputs): RunningSlot {
  const header = inputs.defaultHeader ? resolved.header : undefined;
  const footer = inputs.defaultFooter ? resolved.footer : undefined;
  if (!header && !footer) return slot => slot;
  const heading = resolved.headings.levels.find(l => l.level === 1) ?? resolved.headings.levels[0];
  const body = resolved.bodyText;
  const script = localeScript(inputs.editionLocale ?? locale);
  const local = !!script && script !== 'Latn';
  const sources = defaultSources();
  const candidates: Face[] = heading ? [heading, body] : [body];

  function covers(face: Face, text: string): boolean | undefined {
    if (!sources) return undefined;
    let known = false;
    for (const ch of text) {
      if (skippedChar(ch)) continue;
      const present = sources.hasGlyph(face.fontFamily, face.fontWeight, 'normal', ch);
      if (present !== true) return present;
      known = true;
    }
    return known || undefined;
  }

  function choose(el: ResolvedDesignTextElement, text: string): ResolvedDesignTextElement {
    if (!text || (!local && covers(el, text) !== false)) return el;
    for (const face of candidates) {
      if (face.fontFamily === el.fontFamily) continue;
      const present = covers(face, text);
      if (present || (!sources && local)) {
        return { ...el, fontFamily: face.fontFamily, fontWeight: face.fontWeight };
      }
    }
    return el;
  }

  return (slot, fields) => {
    if (slot !== header && slot !== footer) return slot;
    let elements: ResolvedDesignSlot['elements'] | undefined;
    for (const [i, el] of slot.elements.entries()) {
      if (el.kind !== 'text') continue;
      const replacement = choose(el, resolveDesignText(el.content, fields));
      if (replacement !== el) {
        elements ??= slot.elements.slice();
        elements[i] = replacement;
      }
    }
    return elements ? { ...slot, elements } : slot;
  };
}
