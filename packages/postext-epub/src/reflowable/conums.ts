// Code callouts in the reflowable book (#2010): the glyphs a code line ends
// with, out of a selection and hidden from assistive technology, "(1)"
// where a reading system drops the style sheet (`.pt-conum-p` shows the
// brackets only then, or in the parenthesised glyph).
export function conumSpans(numbers: readonly number[] | undefined): string {
  return (numbers ?? []).map((n, i) => `<span class="pt-conum${i > 0 ? ' pt-conum-next' : ''}" aria-hidden="true"><span class="pt-conum-p">(</span>${n}<span class="pt-conum-p">)</span></span>`).join('');
}
