/*
 * copyright: Copyright (C) 1997, 2008 Juan M. Aguirregabiria
 * title: Hyphenation patterns for Basque
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information on the package,
 *     and http://tp.lc.ehu.es/jma/basque.html for details on Basque hyphenation.
 * language:
 *     name: Basque
 *     tag: eu
 * version: June 2008
 * authors:
 *   -
 *     name: Juan M. Aguirregabiria
 *     contact: juanmari.aguirregabiria (at) ehu.es
 * licence:
 *     text: >
 *         Permission is hereby granted, free of charge, to any person obtaining
 *         a copy of this file and any associated documentation
 *         (the "Data Files") to deal in the Data Files
 *         without restriction, including without limitation the rights to use,
 *         copy, modify, merge, publish, distribute, and/or sell copies of
 *         the Data Files, and to permit persons to whom the Data Files
 *         are furnished to do so, provided that
 *         (a) this copyright and permission notice appear with all copies
 *         of the Data Files,
 *         (b) this copyright and permission notice appear in associated
 *         documentation, and
 *         (c) there is clear notice in each modified Data File
 *         as well as in the documentation associated with the Data File(s)
 *         that the data has been modified.
 *
 *         THE DATA FILES ARE PROVIDED "AS IS", WITHOUT WARRANTY OF
 *         ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
 *         WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 *         NONINFRINGEMENT OF THIRD PARTY RIGHTS.
 *         IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS
 *         NOTICE BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL
 *         DAMAGES, OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE,
 *         DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
 *         TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
 *         PERFORMANCE OF THE DATA FILES.
 *
 *         Except as contained in this notice, the name of a copyright holder
 *         shall not be used in advertising or otherwise to promote the sale,
 *         use or other dealings in these Data Files without prior
 *         written authorization of the copyright holder.
 * hyphenmins:
 *     typesetting:
 *          left: 2
 *          right: 2
 * changes:
 *     - >
 *         February 1997 Patterns created by Juan M. Aguirregabiria, based on the
 *         shyphen.sh script for Spanish by Julio Sanchez, September 1991.
 *     - >
 *         26 June 2008 Generating script rewritten in Ruby and adapted for native
 *         UTF-8 TeX engines, patterns renamed from bahyph.tex to
 *         hyph-eu.tex and added to the hyph-utf8 package.  Functionality should
 *         not change apart from adding ñ by default.
 *
 * Converted from hyph-eu.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from 'hypher';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  patterns: {
    3: "1ba1be1bo1bi1bu1ca1ce1co1ci1cu1da1de1do1di1du1fa1fe1fo1fi1fu1ga1ge1go1gi1gu1ja1je1jo1ji1ju1ka1ke1ko1ki1ku1la1le1lo1li1lu1ma1me1mo1mi1mu1na1ne1no1ni1nu1ña1ñe1ño1ñi1ñu1pa1pe1po1pi1pu1qa1qe1qo1qi1qu1ra1re1ro1ri1ru1sa1se1so1si1su1ta1te1to1ti1tu1va1ve1vo1vi1vu1wa1we1wo1wi1wu1xa1xe1xo1xi1xu1ya1ye1yo1yi1yu1za1ze1zo1zi1zu",
    5: "1l2la1l2le1l2lo1l2li1l2lu1r2ra1r2re1r2ro1r2ri1r2ru1t2sa1t2se1t2so1t2si1t2su1t2xa1t2xe1t2xo1t2xi1t2xu1t2za1t2ze1t2zo1t2zi1t2zu1b2la1b2le1b2lo1b2li1b2lu1b2ra1b2re1b2ro1b2ri1b2ru1d2ra1d2re1d2ro1d2ri1d2ru1f2la1f2le1f2lo1f2li1f2lu1f2ra1f2re1f2ro1f2ri1f2ru1g2la1g2le1g2lo1g2li1g2lu1g2ra1g2re1g2ro1g2ri1g2ru1k2la1k2le1k2lo1k2li1k2lu1k2ra1k2re1k2ro1k2ri1k2ru1p2la1p2le1p2lo1p2li1p2lu1p2ra1p2re1p2ro1p2ri1p2ru1t2ra1t2re1t2ro1t2ri1t2ru",
    6: "su2b2rsu2b2l",
  },
};

export default language;
