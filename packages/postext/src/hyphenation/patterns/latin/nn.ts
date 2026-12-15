/*
 * title: Hyphenation patterns for Norwegian, nynorsk
 * copyright: Copyright (C) 2007 Karl Ove Hufthammer
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Norwegian Nynorsk, nynorsk
 *     tag: nn
 * authors:
 *     - name: Karl Ove Hufthammer
 *     - name: Rune Kleveland
 *     - name: Ole Michael Selberg
 * version: 2007-02-10
 * licence:
 *     text: >
 *         Copying and distribution of this file, with or without modification,
 *         are permitted in any medium without royalty, provided the copyright
 *         notice and this notice are preserved.
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 *
 * Converted from hyph-nn.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';
import patterns from './no.js';

const language: HyphenationLanguage = {
  ...patterns,
  leftmin: 2,
  rightmin: 2,
  exceptions: [patterns.exceptions, "att‧en‧de, bet‧re"].filter(Boolean).join(', '),
};

export default language;
