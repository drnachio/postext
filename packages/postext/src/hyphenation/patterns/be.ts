/*
 * title: Hyphenation patterns for Belarusian
 * copyright: Copyright (C) 2016 Maksim Salau
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * source: https://github.com/hyphenation/hyph-be
 * language:
 *     name: Belarusian
 *     tag: be
 * version: 1.01 (October 2016)
 * authors:
 *   -
 *     name: Maksim Salau
 *     contact: maksim.salau (at) gmail.com
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * licence:
 *     name: MIT
 *     url: https://opensource.org/licenses/MIT
 *     text: >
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
 * changes:
 *     - Version 1.01 <2016/10/03> Added YAML header
 *     - Version 1.00 <2016/09/29> Initial version
 *
 * Converted from hyph-be.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "bZtNchtHGkT3vMisZQds30ZXISn+RciWghstdQaSIIkQSRBXAHiied/LquqCZxbO/F5DZrKyG4UGBO3vPp3snz6dHG757wfzO/6F/77y3z/8943/vnP8frW/R3/fP6jr0o9b50f1Wd2oL+qr+qZu1V3p4VQ9U8/VC/VSvVKv1ZuT/cPvlfuwqlxmch/MZSYXJRclFyUXJRclFyUXJffBXJRclFyUXJRclFyUXJTctbkouetV5a7N5Qi5KLkouSi5KLkouSi5KLlrc1FyUXJRclFyUXJRctGbk4/byi19UNfoityaH9VndaO+qK/qm7pVd6Xklp6p5+qFeqleqdcq6310vSjrRVnvo+t9XNV6OcIaUdaIskaUNaKs8dE1oqwRZY0oa0RZI8oaUdaIkvVsFkoWStazWcxkPa+qW2a6RclFyUXJRclFyX02FyUXJRclFyUXJRclFyV3Yy5KLkruxlxmclFyN6vKZSYXJRclFyUXJXdjLkouSi5KLkouSi5KLkrui7kouSi5L+Yyk4uSi5L7sqpcZnJRclFyUXJfzEXJRclFyUXJRclFyUXJfTUXJRcl99VcZnJRclFyUXJfV5XLTC5KLkruq7kouSi5KLkouSi5KLkouW/mouSi5L6Zy0wuSi5KLkouSu7bqnKZyUXJfTMXJRclFyUXJRclFyUXJXdrLkouSu7WXGZyUXJRclFyUXJRcrerymUmd2suSi5KLkouSi5KLkouSu7OXJRclNyduczkouSi5KLkouSi5KLk7laVuzMXJRclFyUXJRclFyUXvTk5nFZu6YO6LiW35kf1Wd2oL+qr+qZu1R26IpeZ3NJz9UK9VK/Ua5XcM3NRclFyz8xlJhclFyUXJRclFyUXJRcl96zWezhbVS4zuSi5KLkouSi5KLnn5qLkouSem8tMLkouSi5KLkouSi5KLkruubkoueerymUmFyUXJRclFyX3wlyUXJTcC3OZyUXJRclFyUXJRclFyUXJvTAXJRcl92JVuczkouSi5KLkXpqLkouSe2kuM7kouSi5KLkouSi5KLkouZfmouSi5KLkXq4ql5lclFyU3CtzUXJRcq/MZSYXJRclFyUXJRclFyUXJffKXJRclFyUXJTcq1XlMpOLknttLkouSu61uczkouSi5KLkouSi5KLkouRem4uSi5KLkouSi5J7vapcZnJvzEXJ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",
};

export default language;
