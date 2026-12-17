/*
 * title: Hyphenation patterns for Polish
 * copyright: Copyright (C) 1987-1995 Hanna Kołodziejska, Bogusław Jackowski, Marek Ryćko
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Polish
 *     tag: pl
 * version: 3.0a, Wednesday, May 17th, 1995
 * authors:
 *   -
 *     name: Hanna Kołodziejska
 *   -
 *     name: Bogusław Jackowski
 *     contact: b_jackowski (at) gust.org.pl
 *   -
 *     name: Marek Ryćko
 *     contact: marek (at) do.com.pl
 * licence:
 *     - This file is made available under any of the following licences:
 *     -
 *         name: MIT
 *         url: https://opensource.org/licenses/MIT
 *         text: >
 *             Permission is hereby granted, free of charge, to any person
 *             obtaining a copy of this software and associated documentation
 *             files (the “Software”), to deal in the Software without
 *             restriction, including without limitation the rights to use,
 *             copy, modify, merge, publish, distribute, sublicense, and/or sell
 *             copies of the Software, and to permit persons to whom the
 *             Software is furnished to do so, subject to the following
 *             conditions:
 *
 *             The above copyright notice and this permission notice shall be
 *             included in all copies or substantial portions of the Software.
 *
 *             THE SOFTWARE IS PROVIDED “AS IS”, WITHOUT WARRANTY OF ANY KIND,
 *             EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 *             OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *             NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 *             HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 *             WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 *             FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 *             OTHER DEALINGS IN THE SOFTWARE.
 *     - text: >
 *         This macro file belongs to the public domain
 *         under the conditions specified by the author of TeX:
 *
 *            “Macro files like PLAIN.TEX should not be changed in any way,
 *             except with respect to preloaded fonts,
 *             unless the changes are authorized by the authors of the macros.”
 *
 *                                                   Donald E. Knuth
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - The first version of the patterns was developed
 *           by Hanna Kołodziejska (1987).
 *     - The adaptation to the LeX format (see below) and extensive modification
 *           were done by Bogusław Jackowski & Marek Ryćko (1987--1989).
 *     - The hyphenation rules were further improved and adapted to the
 *           TeX 3.x requirements by Hanna Kołodziejska (1991).
 *     - Lone-standing version (3.0a) of patterns was prepared (under pressure
 *           from LaTeX users) by Bogusław Jackowski and Marek Ryćko, following
 *           Mariusz Olko's suggestions, 1995.
 *     - The LeX format mentioned above was the first version of the adaptation
 *           of TeX to the Polish language. The next version is called MeX.
 *
 * Converted from hyph-pl.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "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",
  exceptions: "be‧zach, be‧zami, by‧naj‧mniej, gdzie‧nie‧gdzie, ina‧czej, na‧dal, ni‧gdy, ni‧gdzie, niech‧że, niech‧by, ow‧szem, pó‧łach, pó‧łami, pó‧łek, pod‧ów‧czas, przy‧naj‧mniej, skąd‧inąd, tró‧jach, tró‧jami, tró‧jek",
};

export default language;
