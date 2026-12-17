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
