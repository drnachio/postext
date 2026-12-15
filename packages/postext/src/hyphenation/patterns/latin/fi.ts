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
  compressed: "RZRbkqQgFET/2Q30giqoFhVfOCJGuJ9aQ22gNjYnoafng7zX5PAUsE9v7DNQIiVRCuU2tsPv8Dv8Dr/D7+R/XpK3sT1ED9FD9BA9RA8x4A/4A/6AP+AP8tVyUMsRYoQYIUaIEWKEGEWMIiaICWKCmCAmiAliEjGJmCFmiBlihpghZohZxCxigVggFogFYoFYIBYRi4gVYoVYIVaIFWKFWEWsIjaIDWKD2CA2iA1iE7GJ2CF2iB1ih9ghdohdxC7igDggDogD4oA4IA4Rh4gMkSEyRIbIEBkii8giTogT4oQ4IU6IE+IUcYq4IC6IC+KCuCAuiEvEBfF5udske5vPm8RbfOSNRYZUgpTqnxwlf5kHH6a4bJ5uoRymo/TkPXEgDsSZuNdymG/iH3eZ23qHJFrbW1lxdPmFieJ+XjV/tbzVSgtTqvp2JljvTZQkSWkSApMvhQokSJLk86Kb2EKo4euGUQJVw90C5psFehsikqLGiRqnQMgjlTBOtElSjGdwSTBBWaSJJEkYpnqqRZJJ6gAJkvpZ5xhNEoIkU9RBEVJYm0Rr0aLZhuDM4Xw2i8TO7Gb+dqM5M/I9ssk2n6j3NjopPMpGomxhoO+q1KLN4R9EplUVHtWvYd5VcdDm0Coyp6r4cyjZ8i443SNOgN4Kp7OM6l1wOuOciKot14nnbOj+V2f+p7qztQfWpLtT++G06OxzgNj6JWm04/QKezgUXLaeK6LADStLIjPP+Pyiwb1oITsNtbhLUBr1eniXo99+4tkiv1r1jjvnthYfdxfJ6/fJ7aoxbYp+a99+4/YrRt4dRcerpMn8RkZoHe7hbM7CUH6ZQ9RUqQquK7lWTZ77S3KzDxW+3cjNbv0y4drPynkkudmSfx2GNqeWaBF7zPPPqDFX6n8WXRf84zerLQLT5Nl45FLcod/bJj6j9i8=",
};

export default language;
