/*
 * title: Hyphenation patterns for Panjabi
 * copyright: Copyright (C) 2016 Santhosh Thottingal
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/santhoshtr/hyphenation/
 * language:
 *     name: Panjabi, Punjabi
 *     tag: pa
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
 * Converted from hyph-pa.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    2: "ਅ1ਆ1ਇ1ਈ1ਉ1ਊ1ਏ1ਐ1ਓ1ਔ1ਾ1ਿ1ੀ1ੁ1ੂ1ੇ1ੈ1ੋ1ੌ11ਕ1ਖ1ਗ1ਘ1ਙ1ਚ1ਛ1ਜ1ਝ1ਞ1ਟ1ਠ1ਡ1ਢ1ਣ1ਤ1ਥ1ਦ1ਧ1ਨ1ਪ1ਫ1ਬ1ਭ1ਮ1ਯ1ਰ1ਲ1ਲ਼1ਵ1ਸ਼1ਸ1ਹ",
    3: "2‍21‌12ਁ12ਂ12ਃ12੍22ੰ22ੱ2",
  },
};

export default language;
