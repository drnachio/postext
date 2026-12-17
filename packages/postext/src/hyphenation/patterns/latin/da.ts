/*
 * title: Hyphenation patterns for Danish
 * copyright: Copyright (C) 1994 Frank Jensen
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Danish
 *     tag: da
 * version: 2011-01-11
 * authors:
 *   -
 *     name: Frank Jensen
 *     contact: frank.jensen (at) hugin.com
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1.3
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-3.html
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
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - 2011-01-11 - remove support for OT1 encoding
 *
 * Converted from hyph-da.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "RVdblusoslXsUA1IC+jpeGELyyQI1AHSva75ZI4h/zWxXiGf6v7Ti1fsV2iYvNzp7hEQUSEWb3oEmvV2p+c/z3daPpeCN6VaIB57o+w7wo2FG62f93vG+UPF589AqqvQFgTZQ+oDO0nI1PzKXT9YkPydA7ov48HhNs5jYeHzG++p4fzB+UvdL5A33hsdYUZsqDh/JA3Gm7bh3jqWHlF8fvNB950eL5q9HiU+xwPvP7OE55M7UgvruCGHFbvQM//39VJxfn+uJ0p5R5WOXbhfj38ph4J60Fp1xPWk+Gsw1a17yFw4htJp89AvO8n5PVOzW+Q38vmNuq5csIUHS11u6L5zyKPcxsYVe2ahHhbEGXL+pBvt80GHlxW7HnYerM/poPtUMKPRY3rgdaN5KjD+iWD1QHWDhN4pTKmiFHp2WlwocyhcV3qZDn9D6PTlQrlRNrF03uBiaVwFIQfe0Wh14YvrgbpRmV6c+YA7f+7wCTPiikZVbrS5F28W4YEcbqOMDdVIIPFPljtCatwa4lq5bGPH+VuoTXdeLNcN5qUzFqQbStSSCPqN+vTkzB0m8QZfDtwhoaHR4eo6OG+fU8a84Llwgyx0P3/o8abZSjgC5Pw9KOS4Ql4HLV8Uy5OS3/hAnSFvyv7Oy8wrwozzt1E5f2mrSauNt8H5M5OEFrh37LphoWaDcPcrYuPOO9IbSovM623s6GGt4zZ2/uKLojeEVFguWu3uwJzpCEqe4V/dLMPNB4MyNTaJ7mHq7LJHtF1oDmIiol9KdfQKYlCPMBsqwXZHdZ1wBEtbnaid34Z6zIbesxM6f8RFOn8PI4OfAnLgyJXfEM+BI1pE9xN/nu44ApkHXvhCCsied5QdW4RUNM8PTly5hzGin79kl/BkZW53sZBLngUVW+CKLjg8nz/4m+4uq1G47OlpBFYiLS4WbpFic53S7iibBNcirXbzVGxyQuL8k3p1x3CfvtA6mVbJdfwfeduj0peb5S4wUuFkp+haomrEwy4Cpzw7f2dDzSXabXNd6O3a8AhOKkVbKZlhnu6YLZ5YkJCxYkNLET3gIKNV6J5sW3kn50v3qAekNt7RhbxtFKzEBW7mliAuSKQ4BbhMzfnCsfChlfq22F2m7irvtN/dECaf8Yh4IXk+kH3jiCrYBKKgdM//wHR4jnz+kPFPTly4466e+RQsO2LBV0AKnHlH9jMHHcPnD5+/qEpr8byvete/WHjHrvZyBHUkO1d8uZCRQ8LqZxRfuEL8MiZWYO84TJAnOT/zwhuS8EXuovxWr+2fhf4f5zd5mz3dm6HZSBhjgW1d4LyweMzBjtkpQpRc85SNT6NAL9epwW5KkWJahfOJtmhIpqSexQ0uLIHrwV14L3z+FlQ3Uw/JtuGp8F3ovZAUO4uu9TvIdE+uVz4iefsIWJqh8GU5T1StRMgUCp2/Vlwow3JNo5MoBXQGMl46ntekXWm9zzjIqvJFlezqgWZ7nANnrznUK94zBdMgJhaKpnXYO85fS23yrFCYKloIjYiXt9Rto7244RVcw9yMjoENXBxVlyofgfZieTZ0VDvEyeOBkLkoZQJyRetqiR+m7NiVKdfO75gFako3pcgLSamxcMT6gU7BVAvdcvywrT04co/olRVhFfY9B2QXZ7SVXFQ3qKhOOGGLLGi7V/BpVm09jVCaMowEPmD7DicRquxswsIJLnyNmXcFGLYdmE3H0ib0IBPVYrlNJK5TMxt1J+E2fBm/XE4FIZdoDlaCoE0Uku2V8hqyneNfsyMJjnbThjQl5HC5mQq39UC2vNG9cJAXjnpJeMcd2Se0vitWCbY7D9c6smsUTeDWLwvhg9q0wfii+z+ubXFDtGHI010ZVyfVXUW+ICAzy8c131fAosdLbkf4qNduDd0FebJ/klt3tC/ydjGC2QjNypbL25ujYNdKz1jsODuKdvFwFWUJJSqZqp13ai4WhDZRN5V2l4d1umO5yFs+9quEJaPSuIQROStqPfzDFyEXy4KW1J0omgRbtQ5vWoMS0M5e4dDY5wPBNdqnHIcy3fFQWegaulhLO3f/v1nNRb2kVrGr+1eZIRcqlXd+42+ySyUXJCMdKlilnRLJtTimcaNgZw/nueWxYw3F/tVdQLUfRbmqu6qqHdfHHd7mgOhztEOdHgh/YitqAAUyXrWi7GdtWtRflfGmjbdxGdMoY78CUL8m6xvmWLC4yiGNGXJl2ks9Nr+vsxzYi1rd3eRIs5PIjfdCTye0XPxIFP/VnDpZopocbSZfPa9MvmjHoodSw3Rx5YrZNTpsG7apf6D6FJQ72ewLpGrmZDTt+zSPvFteFCbxMDtc066Rdnen89sM/97tIB9iXpJX6WQUrb3XPLlM8cPSqyRaCzR1pV4vb/uTMnZ2XvChhjvQXRUOOZILpTWk80dNpCXhvmsI+swSx/9FzvktOH8yeRcbzVY994Ite252H7f6Jx49ytKC/ataoaS5vlZLdbrDbKrohmqLo2YLdXMJz4nvaoezp7dtQ5u8XMZ/ecSKLav1K+X9U4MqK1JHIBtmpPMb6xsldj2gi6Xja0d+o65N/2PO30Terp7mt6VgW6Bo71lzylKuRs2YNkvd+aYN8vltxQ19eilcZFrkjkMrJx5Nk6Gd39jnpsv7or6u/cZl/Nwc6vQnG4JmGXy+WqAcbXNUJ01OPSvEriTVHQqyh9uE9zzsk/47KZuhdtivFoFMRD5/Pu1cRYtkxYSF3LJrHfIbW8C/0ZLnqkYDJ3T1jIv2LmiGku1+FNo+XQtfZsfNDodRQ+2qgS/tjiL0zwFtRyfvPmFnswssYaFo9U+BskWbhve0Xeq7WpPKx0d3f5rNSE5ZGD8yXXdUdCPqlOcPJZMjtBalORIT0vB3dHU4v6cZgUzWDVw7aomkuT6cP5NcLWuAnkab0wv4xQmHpNmVDlxluZtMi/NojnIOlso0C8n14epHdb/h/J2+tLaXVMJlJTqtNq+06qYu5LohUUsO5j8=",
};

export default language;
