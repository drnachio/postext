/*
 * title: Hyphenation patterns for Croatian
 * copyright: Copyright (C) 1994, 1996, 2011, 2015 Igor Marinović
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Croatian
 *     tag: hr
 * authors:
 *   -
 *     name: Igor Marinović
 *     contact: marinowski (at) gmail.com
 * licence:
 *     - This file is available under any of these licences:
 *     -
 *         name: LPPL
 *         version: 1
 *         or_later: true
 *         url: http://www.latex-project.org/lppl/lppl-1-0.html
 *     -
 *         text: >
 *             Permission is hereby granted, free of charge, to any person obtaining
 *             a copy of this file and any associated documentation
 *             (the "Data Files") to deal in the Data Files
 *             without restriction, including without limitation the rights to use,
 *             copy, modify, merge, publish, distribute, and/or sell copies of
 *             the Data Files, and to permit persons to whom the Data Files
 *             are furnished to do so, provided that
 *             (a) this copyright and permission notice appear with all copies
 *             of the Data Files,
 *             (b) this copyright and permission notice appear in associated
 *             documentation, and
 *             (c) there is clear notice in each modified Data File
 *             as well as in the documentation associated with the Data File(s)
 *             that the data has been modified.
 *
 *             THE DATA FILES ARE PROVIDED "AS IS", WITHOUT WARRANTY OF
 *             ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
 *             WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *             NONINFRINGEMENT OF THIRD PARTY RIGHTS.
 *             IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS
 *             NOTICE BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL
 *             DAMAGES, OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE,
 *             DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
 *             TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
 *             PERFORMANCE OF THE DATA FILES.
 *
 *             Except as contained in this notice, the name of a copyright holder
 *             shall not be used in advertising or otherwise to promote the sale,
 *             use or other dealings in these Data Files without prior
 *             written authorization of the copyright holder.
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - Late 1994 first version
 *     - Beginning of 1996 much more improved version (date of last change: 19.03.1996).
 *     - In summer 2008 patterns incorporated into hyph-utf8 and renamed from hrhyph.tex to hyph-hr.tex.
 *     - 06.06.2011 LPPL licence added.
 *
 * Converted from hyph-hr.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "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",
};

export default language;
