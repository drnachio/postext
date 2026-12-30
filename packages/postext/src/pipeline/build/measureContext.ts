// A build leaves its dictionary, exceptions and limits active for
// subsequent public queries. The other paragraph settings are local to
// a composition pass (see measuringAsFound).
import type { ResolvedConfig } from '../../vdt/document.js';
import { initHyphenator } from '../../measure/font.js';
import { setHyphenationLimits } from '../../hyphenation/hyphenate.js';

export function configureHyphenation(config: ResolvedConfig) {
  // The document's hyphenation dictionary, set whatever the alignment: every
  // hyphenating text shares it — body text, paragraph styles, callout bodies,
  // design text — and so do the words wider than their measure, divided at a
  // syllable even in ragged text. Left unset, a build would hyphenate with
  // whichever dictionary the previous one (or the default, en-us) chose.
  // With the words the document keeps whole (#699); the names of the
  // authors it cites join them below, once its references are read.
  const { exceptions, exceptionsByLanguage, capitalized } = config.bodyText.hyphenation;
  const hyphenationRules = { exceptions, exceptionsByLanguage, capitalized };
  initHyphenator(config.bodyText.hyphenation.locale, hyphenationRules);
  // And its limits (shortest word, letters before and after a break), set
  // (or cleared) every build for the same reason.
  setHyphenationLimits(config.bodyText.hyphenation);
  return hyphenationRules;
}
