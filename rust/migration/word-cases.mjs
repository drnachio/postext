// DOCX is three user-facing variants and two writers. Keep the source
// small enough to isolate formatting, story and anchor regressions.
const items = [
  ['body', 'A quiet room. A blue door.\n\nAnother paragraph.'],
  ['marks', '# Dusk\n\nA **small** light in *the* garden. [Visit](https://example.net).'],
  ['unicode', 'La niña vio un 🦉. Café and Cafe\u0301. A narrow\u202fspace, a nonbreaking\u00a0space and a soft\u00adhyphen.'],
  ['escaping', 'A & B, <3 and "tea".\n\n[One](https://example.org/a?b=1&c=2)[Two](https://example.net).'],
  ['styles', '# A page\n\n## A smaller heading\n\n### A third\n\nOne **bold** and *sloped* word. ~~Removed~~ and `plain code`.'],
  ['lists', '- First\n- Second\n  - Child\n- Third\n\n3. Three\n4. Four'],
  ['notes', 'Text[^a] and more.\n\nThe other paragraph.[^b]\n\n[^a]: The **first** note.\n[^b]: Another note.'],
  ['table', 'A table follows.\n\n| Fruit | Price |\n| :--- | ---: |\n| Lime | 10 |\n| Plum | 12 |'],
  ['code', '> A **quoted** sentence.\n\n```rust\nlet sum = x + 1;\nprintln!("{sum}");\n```'],
  ['formula', 'The value is $x^2 + 1$.\n\n$$\n\\frac{a}{b} + \\sqrt{2}\n$$'],
  ['frontmatter', '---\ntitle: Rain\nauthor: Ana\n---\n\n# Rain\n\nThe blue door.'],
  ['line', 'A forced break.  \nHere.\n\nA natural\nline break.'],
  ['page', 'A page.\n\n:::pagebreak\n\nAnother page.'],
  ['refs', '# Start {#start}\n\nRead [again](#start) or see :ref{id="start"}.'],
  ['chips', 'Total :chip[52.5]{style="field" field="row.price" format="currency"}.'],
  ['rtl', 'مرحبا بالعالم. ٣٤.\n\nשלום עולם.\n\nOne מילה two.'],
  ['japanese', '山の上で、小さな灯が揺れた。次のページ。'],
  ['long', Array.from({length:11}, (_,i)=>'A new line in the garden '+i+'. '+('There was a lamp by the gate. '.repeat(5)).trim()).join('\n\n')],
  ['chapters', ['# The first\n\nOne chapter.', '# The second\n\nA final page.']],
  ['blank',''],
];
export const stories=items.map(([id,source])=>({
  id, chapters:(Array.isArray(source)?source:[source]).map((markdown,i)=>({
    id:(i===0?'one':'two')+'.md',title:i===0?'Dawn':'Dusk',markdown,
  })),
}));
export const variants=['semantic','formatted','facsimile'];
