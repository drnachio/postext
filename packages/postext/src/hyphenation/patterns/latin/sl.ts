/*
 * title: Hyphenation patterns for Slovenian
 * copyright: Copyright (C) 1990 Matjaž Vrečko
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Slovenian
 *     tag: sl
 * version: 2.3
 * authors:
 *   -
 *     name: Matjaž Vrečko
 *     affiliation: TeXCeX
 *     contact: matjaz (at) mg-soft.si
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-0.html
 *     -
 *         name: MIT
 *         url: https://opensource.org/licences/MIT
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
 *     - 1990       First version of `hyphen.si' (Matjaž Vrečko, TeXCeX)
 *
 *     - >
 *         Some cosmetic changes done later on, but none of these apply any more;
 *         the patterns are still the same as they were originally:
 *     - 1994-05-17 Use of code page 852 in patterns (Leon Žlajpah)
 *     - 1995-04-06 Release of `sihyph21.tex'
 *     - 1995-06-20 >
 *             Added \slovenehyphenmins
 *             Release of `sihyph22.tex'
 *     - 1997-15-04 >
 *             Some changes concerning "c, "s, "z and ...
 *             Release of `sihyph23.tex'
 *     - 2007-01-20 >
 *             `sihyph23.tex' renamed to `slhyph.tex'
 *             (sl is the proper language code for Slovenian)
 *
 * Converted from hyph-sl.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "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",
};

export default language;
