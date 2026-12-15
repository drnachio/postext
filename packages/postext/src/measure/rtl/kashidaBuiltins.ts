// Built-in kashida pattern sets (data/*.pat of raqim-kashida, verbatim
// but for comments shortened).

export const NASKH = String.raw`
# Classical Arabic Naskh, after Benatia, Elyaakoubi & Lazrek (2006),
# TUGboat 27(2):137–146, fig. 25, overridden by Fawzi Salim Afifi,
# "Learning Arabic Calligraphy", part 3. 9\6 recommended, 6\3 neutral,
# 3\0 discouraged; [:4:] makes 4-letter runs best.
[:4:] @Beh 9\6 @Tah
[:4:] @Beh 6\3 {@Alef @Meem @Noon @Heh}
[:4:] @Beh 3\0 {@Hah @Dal @Reh @Lam}
[:4:] @Hah 9\6 @Tah
[:4:] @Hah 3\0 {@Alef @Hah @Dal @Reh @Ain @Kaf @Lam @Meem @Noon @Heh @Waw}
[:4:] @Ain 9\6 @Tah
[:4:] @Ain 3\0 {@Alef @Hah @Dal @Reh @Ain @Lam @Meem @Noon @Heh}
[:4:] {@Seen @Sad @Tah} 6\3 {@Alef @Beh @Reh @Seen @Sad @Tah @Kaf @Lam @Noon}
[:4:] {@Seen @Sad @Tah} 3\0 {@Hah @Dal @Ain @Feh @Qaf @Meem @Heh @Waw}
[:4:] @Feh 9\6 @Tah
[:4:] @Feh 6\3 @Alef
[:4:] @Feh 3\0 {@Hah @Dal @Reh @Ain @Lam @Meem @Waw}
[:4:] @Meem 6\3 {@Tah @Dal @Reh}
[:4:] @Meem 3\0 {@Alef @Hah @Ain @Kaf @Lam @Meem @Noon @Heh @Waw}
[:4:] @Heh 6\3 @Beh
[:4:] @Heh 3\0 {@Alef @Seen @Reh @Dal @Lam @Heh}
# A word ending in a pronoun heh is best stretched just before it.
* 9 @Heh .
# Afifi: nothing before sad, ain, waw, heh or a final feh/qaf/yeh (hah
# connects from the top), nothing after kaf or lam.
! {@Hah @Sad @Ain @Waw}
! {@Feh @Qaf @Yeh @Yeh_Barree} .
{@Kaf @Lam} !
# An initial beh before a high medial tooth, or before the ascending one.
. @Beh 2 @Beh {@Beh @Seen}
. @Beh 6 @Beh {@Noon @Reh} .
. @Beh ! @Beh @Beh {@Reh @Noon} .
`;

export const SIMPLE = String.raw`
# The Microsoft rules, weakest first.
3 * .
4 {@Waw @Ain @Qaf @Feh} .
5 @Beh {@Reh @Yeh @Yeh_Barree} .
6 {@Alef @Tah @Lam @Kaf @Gaf} .
7 {@Heh @Dal} .
{@Seen @Sad} 8 *
@Tatweel 9
@Lam ! @Alef
`;

export const NASTALIQ = String.raw`
# Naskh tailored after Afifi's Silsilat taalim al-khatt al-arabi, part 9.
use naskh
* 6\3 @Heh .
@Seen 9
{@Kaf @Lam} !
. @Beh !
! {@Ain @Feh @Qaf @Tah @Hah @Sad @Waw}
! @Heh *
! {@Yeh @Yeh_Barree} .
`;
