/*
 * title: Hyphenation patterns for Tamil
 * copyright: Copyright (C) 2016 Santhosh Thottingal
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/santhoshtr/hyphenation/
 * language:
 *     name: Tamil
 *     tag: ta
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
 * Converted from hyph-ta.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    2: "ா1ி1ீ1ு1ூ1ெ1ே1ை1ொ1ோ1ௌ11க1ங1ச1ஜ1ஞ1ட1ண1த1ந1ப1ம1ய1ர1ற1ல1ள1ழ1வ1ஷ1ஸ1ஹ",
    3: "2‍21‌11அ11ஆ11இ11ஈ11உ11ஊ11எ11ஏ11ஐ11ஒ11ஓ11ஔ12ஂ12ஃ12ௗ12்1",
    4: "2க்12ங்12ச்12ஞ்12ட்12ண்12த்12ன்12ந்12ப்12ம்12ய்12ர்12ற்12ல்12ள்12ழ்12வ்12ஷ்12ஸ்12ஹ்1",
  },
};

export default language;
