/*
 * title: Hyphenation patterns for Lithuanian
 * copyright: Copyright (C) 1992 Sigitas Tolušis, Yannis Haralambous
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: http://www.vtex.lt/tex/littex/index.html
 * language:
 *     name: Lithuanian
 *     tag: lt
 * authors:
 *   -
 *     name: Vytas Statulevičius
 *     contact: vytas (at) vtex.lt
 *   -
 *     name: Sigitas Tolušis
 *     contact: sigitas (at) vtex.lt
 *   -
 *     name: Yannis Haralambous
 *     contact: yannis.haralambous (at) telecom-bretagne.eu
 * licence:
 *     name: MIT
 *     url: https://opensource.org/licenses/MIT
 *     text: >
 *         Permission is hereby granted, free of charge, to any person
 *         obtaining a copy of this software and associated documentation
 *         files (the "Software"), to deal in the Software without
 *         restriction, including without limitation the rights to use,
 *         copy, modify, merge, publish, distribute, sublicense, and/or sell
 *         copies of the Software, and to permit persons to whom the
 *         Software is furnished to do so, subject to the following
 *         conditions:
 *
 *         The above copyright notice and this permission notice shall be
 *         included in all copies or substantial portions of the Software.
 *
 *         THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *         EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 *         OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *         NONINFRINGEMENT.  IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 *         HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 *         WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 *         FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 *         OTHER DEALINGS IN THE SOFTWARE.
 * changes:
 *     - First version in LT encoding (modified T1): Vytas Statulevičius <vytas at vtex.lt>
 *           and Yannis Haralambous (Vilnius, March 4, 1992)
 *     - Conversion into Latin 7 and aditional support files (babel, fonts):
 *           Sigitas Tolušis <sigitas at vtex.lt> (2002-11-20)
 *     - Adaptation for hyph-utf8: Mojca & Arthur (see below), October 2008
 * hyphenmins:
 *     generation:
 *         left: 2
 *         right: 2
 *
 * Converted from hyph-lt.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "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",
};

export default language;
