/*
 * title: Hyphenation patterns for Marathi
 * copyright: Copyright (C) 2016 Santhosh Thottingal
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/santhoshtr/hyphenation/
 * language:
 *     name: Marathi
 *     tag: mr
 * version: 0.9.0 2016-01-16
 * authors:
 *   -
 *     name: Santhosh Thottingal
 *     contact: santhosh.thottingal (at) gmail.com
 * licence:
 *     - This file is available under any of the following licences, at your option:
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
 * Converted from hyph-mr.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    2: "अ1आ1इ1ई1उ1ऊ1ऋ1ॠ1ऌ1ॡ1ए1ऐ1ओ1औ1ा1ि1ी1ु1ू1ृ1ॄ1ॢ1ॣ1े1ै1ो1ौ11क1ख1ग1घ1ङ1च1छ1ज1झ1ञ1ट1ठ1ड1ढ1ण1त1थ1द1ध1न1प1फ1ब1भ1म1य1र1ल1ळ1व1श1ष1स1ह",
    3: "2‍21‌12ँ12ं12ः12ऽ12॑12॒12्2",
  },
};

export default language;
