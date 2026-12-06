import { describe, expect, it } from 'vitest';
import { blocks, edit } from './kit.js';

// #1791: text taken away and marks put on. The range of a delete is the
// one the viewer works out: for a Backspace, from the caret place before
// to the caret (`‹…›`), which at the start of a block holds no text.

type Row = [name: string, before: string, input: string, after: string | null, reads?: string[]];

function check(rows: Row[]) {
  it.each(rows)('%s', (_name, before, input, after, reads) => {
    const out = edit(before, input);
    expect(out).toBe(after);
    if (out && reads) expect(blocks(out)).toEqual(reads);
  });
}

describe('deleting inside a block', () => {
  check([
    ['a character', 'One‹ ›two', 'deleteContentBackward', 'One|two', ['p: Onetwo']],
    ['a word', 'One ‹two ›three', 'deleteWordForward', 'One |three', ['p: One three']],
    ['an escaped character goes with its backslash', 'a \\‹*› b', 'deleteContentBackward', 'a | b', ['p: a  b']],
    ['a whole bold word: its marks go too', 'a **‹bold›** c', 'deleteContentBackward', 'a | c', ['p: a  c']],
    ['across two marks: both stay closed', '**bo‹ld** and *it›alic* x', 'deleteContentBackward', '**bo|**_alic_ x', ['p: <b>bo</b><i>alic</i> x']],
    ['between two bold runs: one run', '**a**‹ x ›**b**', 'deleteContentBackward', '**a|b**', ['p: <b>ab</b>']],
    ['part of a link: the link stays', 'a [li‹nk](http://x.y) c›d', 'deleteContentBackward', 'a [li|](http://x.y)d', ['p: a lid']],
    ['the whole text of a link: no link', 'a [‹link›](http://x.y) c', 'deleteContentBackward', 'a | c', ['p: a  c']],
    ['the text of a directive: no directive', 'a :underline[‹u›] b', 'deleteContentBackward', 'a | b', ['p: a  b']],
    ['a formula is one character', 'a ‹$x$› b', 'deleteContentBackward', 'a | b', ['p: a  b']],
    ['a note mark is one character', 'a foo‹[^1]› b', 'deleteContentBackward', 'a foo| b'],
    ['a chip is one character', 'a ‹:chip[x]{style=a}› b', 'deleteContentBackward', 'a | b', ['p: a  b']],
    ['a line end inside a paragraph', 'one‹\n›two', 'deleteContentBackward', 'one|two', ['p: onetwo']],
    ['a forced break', 'one‹\\\n›two', 'deleteContentBackward', 'one|two', ['p: onetwo']],
    ['a line end inside a quotation, with the next line\'s mark', '> one‹\n> ›two', 'deleteContentBackward', '> one|two', ['quote: onetwo']],
    ['the whole text of a list item: an empty item', '- ‹one›\n- two', 'deleteContentBackward', '- |\n- two', ['ul: ', 'ul: two']],
    ['the whole text of a heading: an empty paragraph', 'A\n\n# ‹Title›\n\nB', 'deleteContentBackward', 'A\n\n|\n\nB', ['p: A', 'p: ', 'p: B']],
    ['inside a listing, over a line end', '```\na‹b\nc›d\n```', 'deleteContentBackward', '```\na|d\n```', ['code: ad']],
    ['a cut', 'One ‹two ›three', 'deleteByCut', 'One |three', ['p: One three']],
  ]);

  it('a delete that would leave a marker at the start of the line escapes it', () => {
    const out = edit('‹a ›# b', 'deleteContentBackward')!;
    expect(out).toBe('|\\# b');
    expect(blocks(out)).toEqual(['p: # b']);
  });
});

describe('Backspace at the start of a block', () => {
  check([
    ['a paragraph joins the one before', 'One‹\n\n›Two', 'deleteContentBackward', 'One|Two', ['p: OneTwo']],
    ['an empty paragraph goes', 'One‹\n\n›\n\nTwo', 'deleteContentBackward', 'One|\n\nTwo', ['p: One', 'p: Two']],
    ['after an empty paragraph: the empty one goes', 'One\n\n‹\n\n›Two', 'deleteContentBackward', 'One\n\n|Two', ['p: One', 'p: Two']],
    ['a list item first becomes a paragraph', '- one‹\n- ›two', 'deleteContentBackward', '- one\n\n|two', ['ul: one', 'p: two']],
    ['the first list item of the text', '- |two', 'deleteContentBackward', '|two', ['p: two']],
    ['then the paragraph joins the item before', '- one‹\n\n›two', 'deleteContentBackward', '- one|two', ['ul: onetwo']],
    ['a heading first becomes a paragraph, its attributes gone', 'A‹\n\n# ›Title {a="b"}', 'deleteContentBackward', 'A\n\n|Title', ['p: A', 'p: Title']],
    ['a quotation first becomes a paragraph, every line of it', 'A‹\n\n> ›q1\n> q2', 'deleteContentBackward', 'A\n\n|q1\nq2', ['p: A', 'p: q1 q2']],
    ['a paragraph joins the quotation before', '> one‹\n\n›two', 'deleteContentBackward', '> one|two', ['quote: onetwo']],
    ['at the start of the text: nothing', '|One', 'deleteContentBackward', null],
    ['after a box, with text: nothing', ':::callout\nIn\n:::\n\n|After', 'deleteContentBackward', null],
    ['after a box, an empty paragraph goes', ':::callout\nIn‹\n:::\n\n›\n\nAfter', 'deleteContentBackward', ':::callout\nIn|\n:::\n\nAfter', ['<callout>: ', 'p: In', '</callout>: ', 'p: After']],
    ['the first paragraph of a box: nothing', 'A‹\n\n:::callout\n›In\n:::', 'deleteContentBackward', null],
    // #1824: Enter at the end of a box's last paragraph and then Backspace
    // leave the box as it was, its fence on the line under the text.
    ['the empty paragraph that ends a box: its fence stands under the text again', ':::callout\nIn\n\nLast\n\n|\n\n:::\n\nAfter', 'deleteContentBackward', ':::callout\nIn\n\nLast|\n:::\n\nAfter', ['<callout>: ', 'p: In', 'p: Last', '</callout>: ', 'p: After']],
    ['the same in a box of one paragraph', ':::callout\nOnly\n\n|\n\n:::', 'deleteContentBackward', ':::callout\nOnly|\n:::', ['<callout>: ', 'p: Only', '</callout>: ']],
    ['after a formula on its own lines: nothing', 'Ab‹\n\n$$\nx\n$$\n\n›Cd', 'deleteContentBackward', null],
    ['at the start of a listing: nothing', 'A‹\n\n```\n›x\n```', 'deleteContentBackward', null],
  ]);
});

describe('Delete at the end of a block', () => {
  check([
    ['the next paragraph joins', 'One‹\n\n›Two', 'deleteContentForward', 'One|Two', ['p: OneTwo']],
    ['the next list item joins', '- One‹\n- ›Two', 'deleteContentForward', '- One|Two', ['ul: OneTwo']],
    ['a list item joins a paragraph, without its marker', 'a‹\n\n›- b', 'deleteContentForward', 'a|b', ['p: ab']],
    ['a quotation joins a paragraph, without its marks', 'A‹\n\n> ›q1\n> q2', 'deleteContentForward', 'A|q1\nq2', ['p: Aq1 q2']],
    ['a paragraph of two lines joins a list item on one', '- A‹\n\n›q1\nq2', 'deleteContentForward', '- A|q1 q2', ['ul: Aq1 q2']],
    ['a heading keeps its attributes at the end of its line', '# One| {a="b"}\n\nTwo', 'deleteContentForward', '# One|Two {a="b"}', ['h1: OneTwo']],
    ['at the end of the text: nothing', 'One|', 'deleteContentForward', null],
  ]);
});

describe('deleting over several blocks', () => {
  check([
    ['what is left of the last joins the first, which keeps its kind', 'On‹e\n\n- two\n- th›ree', 'deleteContentBackward', 'On|ree', ['p: Onree']],
    ['a box that stands whole in the range goes', 'A‹b\n\n:::callout\nIn\n:::\n\nC›d', 'deleteContentBackward', 'A|d', ['p: Ad']],
    ['a formula on its own lines goes', 'A‹b\n\n$$\nx\n$$\n\nC›d', 'deleteContentBackward', 'A|d', ['p: Ad']],
    ['a box the range only enters keeps its fence', 'A‹b\n\n:::callout\nI›n\n:::', 'deleteContentBackward', 'A|\n\n:::callout\nn\n:::', ['p: A', '<callout>: ', 'p: n', '</callout>: ']],
    ['from a paragraph into a listing: each keeps what is left', 'A‹b\n\n```\nx›y\n```', 'deleteContentBackward', 'A|\n\n```\ny\n```', ['p: A', 'code: y']],
  ]);
});

describe('bold and italic', () => {
  check([
    ['bold on a selection', 'One ‹two› three', 'formatBold', 'One **‹two›** three', ['p: One <b>two</b> three']],
    ['bold off a selection that has it', 'One **‹two›** three', 'formatBold', 'One ‹two› three', ['p: One two three']],
    ['italic on a selection', 'One ‹two› three', 'formatItalic', 'One *‹two›* three', ['p: One <i>two</i> three']],
    ['with nothing selected: the word at the caret', 'One tw|o three', 'formatBold', 'One **‹two›** three', ['p: One <b>two</b> three']],
    ['between two words: nothing', 'One | three', 'formatBold', null],
    ['the spaces at the ends of the selection stay outside', 'One‹ two ›three', 'formatBold', 'One **‹two›** three', ['p: One <b>two</b> three']],
    ['a selection that starts inside a bold run widens it', '**One t‹wo** thr›ee', 'formatBold', '**One t‹wo thr›**ee', ['p: <b>One two thr</b>ee']],
    ['bold off the middle of a run cuts it in two', '**One ‹two› three**', 'formatBold', '**One** ‹two› **three**', ['p: <b>One</b> two <b>three</b>']],
    ['italic inside bold', '**One ‹two› three**', 'formatItalic', '**One *‹two›* three**', ['p: <b>One </b><bi>two</bi><b> three</b>']],
    ['bold over a run of italic', '‹a *b* c›', 'formatBold', '**‹a *b* c›**', ['p: <b>a </b><bi>b</bi><b> c</b>']],
    ['bold over a run of bold takes it in', '‹a **b** c›', 'formatBold', '**‹a b c›**', ['p: <b>a b c</b>']],
    ['over two blocks: each its own run', 'On‹e\n\nTw›o', 'formatBold', 'On**‹e**\n\n**Tw›**o', ['p: On<b>e</b>', 'p: <b>Tw</b>o']],
  ]);
});

describe('a delete whose range is the caret alone takes its unit from the text', () => {
  check([
    ['a character', 'One two|', 'deleteContentBackward', 'One tw|', ['p: One tw']],
    ['a character made of several', 'a👨‍👩‍👧| b', 'deleteContentBackward', 'a| b', ['p: a b']],
    ['a character after a bold word: the mark stays closed', 'a **bold**| c', 'deleteContentBackward', 'a **bol|** c', ['p: a <b>bol</b> c']],
    ['an escaped character', 'a \\*| b', 'deleteContentBackward', 'a | b', ['p: a  b']],
    ['a word and the space after it', 'One two |three', 'deleteWordBackward', 'One |three', ['p: One three']],
    ['a word forwards', 'One| two three', 'deleteWordForward', 'One| three', ['p: One three']],
    ['a character forwards', 'One |two', 'deleteContentForward', 'One |wo', ['p: One wo']],
    ['to the start of the block: lines of the file that read as one are one', 'One\ntwo th|ree', 'deleteHardLineBackward', '|ree', ['p: ree']],
    ['to the break before', 'One\\\ntwo th|ree', 'deleteHardLineBackward', 'One\\\n|ree'],
    ['to the end of a line of code', '```\na| b\nc\n```', 'deleteHardLineForward', '```\na|\nc\n```'],
    ['a line of the page is not known from the text: nothing', 'One two|', 'deleteSoftLineBackward', null],
  ]);
});
