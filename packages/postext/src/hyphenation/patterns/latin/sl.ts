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
