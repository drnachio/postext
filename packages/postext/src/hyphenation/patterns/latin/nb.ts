/*
 * title: Hyphenation patterns for Norwegian, bokmål
 * copyright: Copyright (C) 2004–2005 Rune Kleveland, Ole Michael Selberg, 2007 Karl Ove Hufthammer
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Norwegian Bokmål, bokmål, norsk bokmål
 *     tag: nb
 * authors:
 *     - name: Rune Kleveland
 *     - name: Ole Michael Selberg
 *     - name: Karl Ove HuftHammer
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
 * Converted from hyph-nb.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';
import patterns from './no.js';

const language: HyphenationLanguage = {
  ...patterns,
  leftmin: 2,
  rightmin: 2,
  exceptions: [patterns.exceptions, "at‧ten‧de, be‧tre"].filter(Boolean).join(', '),
};

export default language;
