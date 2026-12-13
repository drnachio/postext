/*
 * title: Hyphenation patterns for Assamese
 * copyright: Copyright (C) 2016 Santhosh Thottingal
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/santhoshtr/hyphenation/
 * language:
 *     name: Assamese
 *     tag: as
 * version: 0.9.0 2016-01-16
 * authors:
 *   -
 *     name: Santhosh Thottingal
 *     contact: santhosh.thottingal (at) gmail.com
 * licence:
 *     - This file is available under any of the following licences:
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
 *     -
 *         name: LGPL
 *         version: 3
 *         or_later: true
 *         url: http://www.gnu.org/licenses/lgpl.html
 *     -
 *         name: GPL
 *         version: 3
 *         or_later: true
 *         url: http://www.gnu.org/licenses/gpl.html
 * hyphenmins:
 *     generation:
 *         left: 1
 *         right: 1
 *
 * Converted from hyph-as.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    2: "অ1আ1ই1ঈ1উ1ঊ1ঋ1ৠ1ঌ1ৡ1এ1ঐ1ও1ঔ1া1ি1ী1ু1ূ1ৃ1ৄ1ৢ1ৣ1ে1ৈ1ো1ৌ1ৗ11ক1খ1গ1ঘ1ঙ1চ1ছ1জ1ঝ1ঞ1ট1ঠ1ড1ড়1ঢ1ঢ়1ণ1ত1থ1দ1ধ1ন1প1ফ1ব1ভ1ম1য1য়1র1ল1শ1ষ1স1হৎ1",
    3: "2‍21‌12়22ঃ12ং12ঁ12ঽ12্2",
  },
};

export default language;
