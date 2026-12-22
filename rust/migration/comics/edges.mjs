// Keep exploratory boundary cases in a separate set so the first
// measured corpus and its checksums remain stable.
const contents = [
  "a ` b  c ` d",
  "A\\\r\n  B",
  "One   \n  two",
  "x  \t\t  y",
  "**A**  B\n\n  c",
  "A \\ \n  z",
  "\\\n  soft",
  "A\\\\ B",
  "  hi    A\tb ",
  "A **X** code `y`[z](link)",
  "A  \\   \n    Yes",
  "Hi ~~and~~ [go  home](img) [x](a)",
  "イ\n  ク",
  "日  \n  月",
  "A\n\n  B",
  "x $1+1$?",
  "Hey [foo](u)",
  "a:tc[20] :ref[id]",
  "One  two\\\n  ・",
  "ab   cd",
  "こんにちは　世界",
  "**Bold**\n  _Soft_",
  "😊💕\tと[リンク](#x)",
  "a{字|じ}b",
  "**前\n  後**",
  "25 $x$ and $y$",
  "Break\\\n  \\ \n  after",
  "One\\\n  \n  Two",
  "A <!--🕰️!--> xyz",
  "`A` **B** *C*"
];
const labels = [
  "Å-９.甲{boo join no #n at='0,1' rotate=15° vertical horizontal}:　Text!",
  "X{size=2× skew=4deg rotate=45x}: **yes**",
  "١٣：　",
  "が: decomp",
  "x{#a at=0.1,0.2 size=5.1}: B"
];
const documents = [
  "  :::page \n  ::panel{text}  \n   word   \n   :::\nnext",
  ":::   strip   \n::panel\nx: Test\n:::\n",
  ":::page\n  \n::panel\nx: Hello\n\n",
  "a\n\n:::page\n::panel\nx: :index[word] Hi!\n:::\n",
  "a\n\n:::page\n::panel\nx: hello\n:::\n\n:::page\n::panel\nx: hello\n:::\n"
];

export function* edges() {
  const cases = [
    ...contents.map(text => ':::page\n::panel\nx: ' + text + '\n:::'),
    ...labels.map(text => ':::strip\n::panel\n' + text + '\n:::'),
    ...documents,
  ];
  for (const [i,text] of cases.entries()) yield {key: 'edge/' + i, text};
}
