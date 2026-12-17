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
  compressed: "1ZhBctpKEIY1gyLpvXr38FpxpTO3masIGQRVduJikyVnEEJGFYTgCv/PiV6NQIkdmxgILLIAWpL/r6d7Znpa9gSzm1jzIVYoOmPeGeVNrLBwX1V363ussOwu6s5YdUbTGZu9weQmVux3V6m7GnRXw87IOmPkno/d1zRW28nutmeQW4WZ1e2nsBpzq1FajYXVqKzG0mrUtscHq7GyGo3V2FjNxGr2bc89Z2o1B1ZzaDUzqzmymmOrnWY7sarl/p7/Fvt97vxK3PIgd5eHM9gt98mqlvOS3Wvv/cG4W3Z1pVx8t6rVn7k+Wn5qe+317/zUR42/58Z8cgyrlt2O4awYHo7w0bwYfw/F3p+b32pv//TX63JzYF66ffV+3tZWOd015r4d8+G12u2F57E8z+HOfhnTofWwy/HOf8/9tv77J627X/21ftq/OezrZ6zpZXPYMu+scs8uwH17zMMrzXt2Je7oCjkeX4F5bxW/WMWvVvHRKrp736zi1Krt5Cq58SxyozG7xUx8FOJjLj5K8bEQH5X4WIqPWnysxEcjPjbiMxGfffGZis+B+ByKz0x8jsTnWPztRDTK18jzUL3PWCBHHTAJmAbMAk4/oOYdlswijj7wHkWAOkCze86HgFMfFXIUH1AgRxNgjeYDGuRYhszCvQp5wCkahdmN0S4NRqMwGnOjURqNp4+oXBgBCgkwlwClBFhIgEoCLCVALQFWEqCRABsJmEjAvgRMJeBAAg4lYCYBRxJwLMF24sK9NFJjYTQqo7E0GrXRWBmNxmhsjGZiNPtGMzWaA6M5NJqZ0RwZzbHRfDCaj39JoNuJcV3tm5P1Jzm4j7E0qPmVozYhrZ/55f106PI5usc7w+HtRTy09CfjevxLD75FV9fLyXfj3kOuhq+vh15dD93s0PnHXT19uZnO20Q9g/IzKhS85wg5vod4wgrNG+XPXKCy7ANZG/cGeflgbjF3G/cRJapdZAvkTEJX3iPUkTsOIk6D3XEQYe6OEqxd7f+P0whL3rH/L8cRE+SY/YM1ZvuEhFjvQchDPmKFpzdy5HT7gCIUEmEuEUqJsJQItURYSYRGImwkYiIR+xIxlYgDiTiUiJlEHEnEsURH1PKe89bW6hCFhJhLiFJCLCREJSGWEqKWECsJ0UiIjYRMJGRfQqYSciAhhxIyk5AjCTmW0Hk9ZjEy+TF/f8epeOyGXP8tAR1Zpdk/sSDdmN7xNYnpOeWuh3V7yL079juHuXg7upuNSyLdP72uVfY5vB46O9Dq7upY9bqOLSRCdXY9C3aZvyTyMnkY7YsZU94z2a/OS/dLHB87kT3khml8Gv3eKH4xil+N4qNRdPe+GcXp37KHtpNrLXQPeey599pCY65Raiw0Ko2lRq2x0q7f2Wgmmn3NVHOgOdTMtHsBGOvtRH3CzENxi9nZ+sJNCBP2mSp+Q4k8RmVcG4Em4iMaD/OWX5zHn3soP7Yy1WHmJwFKD0+xh8UzdXnqIBZeu9L0izyfoK+US8tm9/I15kjfMjMo+MjEtXTKNWufOTVYuEbMw/KVs+p4Z0vldrrr5245NUydxcRD/RZ0eSS09rA6oK+P0a88NIf1q3f1jUL+CaVB4fpVD+vYw+a3wOb3wI3H5B29G9MhPROFHNWntjHHE0rXO5deWz30+9vxbWZfdV375+czx/Q4aP9NaOqqJ1aYMbEe72KPg6Nx6WvcwOPwFP3gF/3QY3aifvhcn3kcna7PfuhHHsdn6Uc7/djjfezxS+zxa+zxMfY4iT1+i73t5Ewux+rTdvI/",
};

export default language;
