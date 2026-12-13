/*
 * title: Hyphenation patterns for Malayalam
 * copyright: Copyright (C) 2016 Santhosh Thottingal
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/santhoshtr/hyphenation/
 * language:
 *     name: Malayalam
 *     tag: ml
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
 * Converted from hyph-ml.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    2: "ാ1ി1ീ1ു1ൂ1ൃ1െ1േ1ൈ1ൊ1ോ1ൌ1ൗ11ക1ഖ1ഗ1ഘ1ങ1ച1ഛ1ജ1ഝ1ഞ1ട1ഠ1ഡ1ഢ1ണ1ത1ഥ1ദ1ധ1ന1പ1ഫ1ബ1ഭ1മ1യ1ര1റ1ല1ള1ഴ1വ1ശ1ഷ1സ1ഹ2ൺ2ൻ2ർ2ൽ2ൾ2ൿ",
    3: "2‍21‌11അ11ആ11ഇ11ഈ11ഉ11ഊ11ഋ11ൠ11ഌ11ൡ11എ11ഏ11ഐ11ഒ11ഓ11ഔ12ഃ12ം12്2ന്2ര്2ള്2ല്2ക്2ണ്2",
    4: "2ന്‍2ല്‍2ള്‍2ണ്‍2ര്‍2ക്‍",
  },
};

export default language;
