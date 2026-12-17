/*
 * title: Hyphenation patterns for Finnish
 * copyright: Copyright (C) 1986, 1988, 1989 Kauko Saarinen
 * notice: This file is part of the hyph-utf8 package.
 *     See http://www.hyphenation.org/tex for more information.
 * language:
 *     name: Finnish
 *     tag: fi
 * version: 2.2
 * authors:
 *   -
 *     name: Kauko Saarinen
 *     affiliation: Computing Centre, University of Jyväskylä, Finland
 * licence:
 *     - text: Patterns may be freely distributed
 * hyphenmins:
 *     typesetting:
 *         left: 2
 *         right: 2
 * changes:
 *     - First release 1986-01 by Kauko Saarinen,
 *     - >
 *         Completely rewritten 1988-01. The new patterns make
 *         much less mistakes with foreign and compound words.
 *         The article "Automatic Hyphenation of Finnish"
 *         by Professor Fred Karlsson is also referred
 *     - 1989-03-08 (vers. 2.2), some vowel triples by Fred Karlsson added.
 *     - 1995-01-09: added \uccode and \lccode by Thomas Esser
 *
 * Converted from hyph-fi.tex by scripts/hyphenation-patterns.mjs; not to be edited by hand.
 */
import type { HyphenationLanguage } from '../../liang.js';

const language: HyphenationLanguage = {
  leftmin: 2,
  rightmin: 2,
  compressed: "bZFtbrMwEIRtL0S9jicHqjaNWzZxWeqPSNwnZ8gFuFhl0qp5X/IHwezM4/FiPCMLnxnZ78Zd6VXsAVEpSadddeyCE6euutkekfhRcMvVLTf7jsiUuAv/mD9WyDP/sJVOW+mMhuyELt0zSNxKn1tp3EoTkj7hfeEiNm31/CtNiOIK0sOsbO2XjWQwesaJx532MYydnLkbR+2LUsCxZlJ8svRTKDvJpc/cFR3bdEaUYnMLr8mdSp+FuxOX2k21y4ECspSZBMfAry8jKSbJ55eVMpwCzRiK9EmKec21InmGnY+C0dvlCsM+iFNxtf60Zx9AAlJQhRXPFEip2iiecXHnIMjeac3e1jY0B0SXrBz2Ucwboh2QzBHJBM9MP+AVDRs8r+wKmtHi5r2Fzcf6lBaoD4Hl1hKkNLceoNBaWb2/3k8nNWdEG2r2JoKzUc/sqtDf7/i7QvXNP619Q2qRL1xMAmdbuH3mNwymZAymNkwIboZbrljLI7c2VnywUZF9K7JC783WlZnZM1zbKFzFeo+2OMVklquvsPhttWc4hV2uPpC4/WyWmw8t9L/lGw==",
};

export default language;
