/*
 * title: Hyphenation patterns for Danish
 * copyright: Copyright (C) 1994 Frank Jensen
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Danish
 *     tag: da
 * version: 2011-01-11
 * authors:
 *   -
 *     name: Frank Jensen
 *     contact: frank.jensen (at) hugin.com
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1.3
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-3.html
 *     -
 *         name: MIT
 *         url: https://opensource.org/licenses/MIT
 *         text: >
 *             Permission is hereby granted, free of charge, to any person
 *             obtaining a copy of this software and associated documentation
 *             files (the "Software"), to deal in the Software without
 *             restriction, including without limitation the rights to use,
 *             copy, modify, merge, publish, distribute, sublicense, and/or sell
 *             copies of the Software, and to permit persons to whom the
 *             Software is furnished to do so, subject to the following
 *             conditions:
 *
 *             The above copyright notice and this permission notice shall be
 *             included in all copies or substantial portions of the Software.
 *
 *             THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 *             EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 *             OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *             NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 *             HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 *             WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 *             FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 *             OTHER DEALINGS IN THE SOFTWARE.
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - 2011-01-11 - remove support for OT1 encoding
 *
 * Converted from hyph-da.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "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",
};

export default language;
