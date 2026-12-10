# A página, a grade e as colunas {#columns lead="Se a linha é o pulso de um livro, a página é sua arquitetura. Margens generosas, uma medida confortável, uma grade de linhas de base compartilhada e colunas que terminam niveladas transformam um documento comum em uma obra com presença." summary="Geometria da página dupla, medida e entrelinha, colunas, grade e equilíbrio"}

Antes mesmo de ler a primeira palavra, o leitor percebe a proporção de uma página aberta. Uma margem interna estreita demais obriga a forçar a lombada para ler as linhas junto ao centro; uma margem externa apertada deixa os polegares cobrindo o texto; colunas desniveladas passam a impressão de rascunho. No Postext, toda essa arquitetura é declarada uma única vez em medidas físicas exatas.

:index{term="medianiz (gutter)"}:index{term="sangria (bleed)"}A :ref{id="page-geometry-spread"} reúne em um só plano todos os elementos geométricos de uma página dupla enfrentada: a linha de **corte** (*trim*), a **sangria** de 3 milímetros que garante que as faixas de cor cheguem sem filetes brancos até a borda guilhotinada, as **margens espelhadas**, os **cabeços vivos**, a **medianiz** entre colunas e a **grade de linhas de base** que amarra todo o conjunto com precisão milimétrica na página dupla aberta sem perder a proporção.

## Geometria da página e formatos habituais

:index{term="margens espelhadas"}Um livro no Postext pode usar qualquer formato padrão da indústria editorial — reunidos na :ref{id="preset-sizes"} — ou dimensões personalizadas em milímetros, polegadas ou pontos. Ao ativar `margins.mirror: true`, as margens esquerda e direita passam a representar **interna (lombada)** e **externa (corte)** e se invertem automaticamente entre página par (verso) e ímpar (recto).

:index{term="formatos de página"}Os fólios também obedecem à lógica do livro: você pode usar algarismos arábicos, romanos minúsculos (`i, ii, iii`) nas páginas pré-textuais ou reiniciar a contagem quando começa o capítulo 1, enquanto o visualizador sempre distingue o número impresso na página de sua posição física no caderno. Essa separação entre fólio lógico e folha física evita erros ao preparar folhas de capa, índices remissivos, anexos ou cadernos especiais, mesmo quando você insere ou remove capítulos inteiros no meio da produção e precisa renumerar o volume em segundos.

## Medida, corpo e entrelinha: o triângulo essencial

:index{term="medida e entrelinha"}Em tipografia há três números inseparáveis: o **corpo** da letra, a **entrelinha** (distância entre duas linhas de base consecutivas) e a **medida** (largura útil da coluna). Se você aumenta a medida, o olho precisa de mais entrelinha para encontrar sem se perder o início da linha seguinte.

Este próprio guia usa uma página de 210 × 280 milímetros com margens de 20 milímetros de cada lado, deixando uma mancha de texto de 170 milímetros. Composta em coluna única, cada linha ultrapassaria 115 caracteres e ficaria cansativa, obrigando o olho a percorrer um trajeto longo demais ao retornar à margem esquerda. Ao dividi-la em duas colunas com medianiz de 7,5 milímetros, cada coluna mede 81,25 milímetros e comporta de 50 a 62 caracteres por linha em Lora de 9,5 pontos sobre 15,6 pontos de entrelinha: exatamente no centro da faixa de maior conforto de leitura para obras técnicas extensas.

:::callout{type="concept" title="A regra prática da medida"}
Mire sempre em **45–75 caracteres por linha** (incluindo espaços) e em uma entrelinha entre **1,35 e 1,5 vez o corpo**. Se o formato for largo (A4, revista ou 21 × 28 cm), adote duas colunas ou coluna e meia em vez de esticar as linhas de ponta a ponta.
:::

## Três estruturas de coluna para cada gênero

O Postext oferece três configurações de coluna prontas para qualquer gênero editorial, mostradas na :ref{id="column-structures"}:

1. **Uma coluna (`single`):** ideal para romances, ensaios, biografias e formatos de bolso ou 15 × 23 cm, em que a leitura linear agradece um bloco limpo e sereno.
2. **Duas colunas (`double`):** o padrão de revistas, manuais técnicos, catálogos e guias ilustrados em formato grande; combina ritmo ágil com tabelas, figuras e boxes de uma ou duas colunas.
3. :index{term="coluna e meia"}**Coluna e meia (`one-and-a-half`):** uma coluna principal ampla junto à lombada e uma coluna lateral estreita na margem externa reservada a figuras, definições, notas ou ícones. É o formato preferido de livros didáticos modernos e manuais científicos.

Entre colunas você pode definir a largura da medianiz (`gutterWidth`) e, se o estilo pedir, traçar um fio vertical divisório que se interrompe de forma limpa diante de faixas, figuras ou títulos de página inteira.

## Títulos com hierarquia e sem cortes infelizes

Os títulos dos níveis `#` a `######` articulam a leitura e estruturam o sumário. No Postext, cada nível define fonte, tamanho, peso, cor, modelo de numeração (`{1}.{2}` para numeração decimal ou vazio se preferir títulos limpos como os deste guia) e se deve abrir página nova respeitando paridade par ou ímpar.

:index{term="capitulares (dropCap)"}Por padrão, `headings.keepWithNext: true` garante que um subtítulo jamais fique órfão no pé de uma coluna sem ao menos duas linhas do parágrafo que introduz. Além disso, o nível 1 pode receber **capitular automática** (`dropCap`) sobre seu primeiro parágrafo — exatamente como a inicial em Fraunces e as três palavras em versaletes que abrem cada capítulo deste manual — e um design completo de abertura com faixa sangrada.

## A grade de linhas de base: harmonia invisível

Ao abrir um bom livro contra a luz, você nota que as linhas da frente coincidem exatamente com as do verso, e que em uma página dupla as linhas da coluna esquerda e da direita ficam perfeitamente alinhadas. Esse efeito vem da **grade de linhas de base**:index{term="grade de linhas de base"}.

No Postext, o ritmo vertical nasce da entrelinha do corpo (15,6 pontos neste guia). Quando um elemento de altura diferente — um subtítulo em Bricolage Grotesque, um boxe, uma lista ou uma fórmula matemática — interrompe esse pulso, o motor ajusta o espaço seguinte na fração exata necessária para que a próxima linha de texto corrido volte a encaixar na grade, como mostra a :ref{id="baseline-and-balance"}.

## Colunas que terminam niveladas

Nada denuncia mais rápido uma diagramação automática medíocre do que uma página cuja coluna esquerda vai até a margem inferior enquanto a direita termina três linhas antes. Para evitar isso, o Postext aplica um **equilíbrio de colunas em três níveis de prioridade**:index{term="equilíbrio de colunas"}:

1. **Respiro sobre títulos:** acrescenta ou absorve até uma linha de grade acima dos subtítulos internos antes de mexer no texto.
2. **Espaço entre blocos:** distribui discretamente pequenos incrementos de ar antes e depois de listas, boxes ou citações.
3. **Ajuste de densidade de parágrafo:** como último recurso em uma página sem títulos nem boxes, pede ao quebrador Knuth–Plass que componha um parágrafo uma linha mais longo ou mais curto sem comprometer a legibilidade.

No fim de um capítulo acontece o ajuste complementar: em vez de encher a coluna esquerda até o fundo e deixar a direita quase vazia, o motor reparte igualmente as linhas restantes entre as duas colunas para que o capítulo feche com elegância e simetria.

## Faixas de página inteira e controle do equilíbrio

:index{term="faixas de página inteira"}Um título de nível 1, uma figura panorâmica, uma tabela larga ou um boxe escuro com números-chave podem ocupar toda a largura da mancha (`span: "page"`). Quando uma faixa cruza a página a meia altura, o Postext equilibra as colunas que ficam *acima* da faixa antes de continuar por baixo dela, garantindo que a leitura siga sempre em ordem clara da esquerda para a direita sem confusão visual.

Se em algum projeto você precisa de controle estrito das regras de layout — por exemplo, proibir que uma lista se parta entre colunas ou impedir que uma figura viaje duas páginas adiante —, pode configurar cada regra nos modos `allow`, `warn` (avisa no painel Verificações) ou `avoid` (o motor busca uma alternativa válida automaticamente).

:::callout{type="try" placement="top"}
Abra o painel **Design › Página e colunas** e altere temporariamente o layout de *Duas colunas* para *Uma coluna* ou ative a sobreposição visual da grade na barra superior do Canvas. Você verá como cada linha do corpo, mesmo após subtítulos e boxes, cai cravada sobre as linhas-guia.
:::

## Quatro receitas testadas de geometria editorial

Se estiver começando um livro novo e em dúvida sobre tamanho de página, margens e colunas, estas quatro combinações clássicas oferecem um ponto de partida sólido e provado na gráfica:

- **Romance ou ensaio literário (150 × 230 mm):** uma coluna tranquila e equilibrada, margens espelhadas de 22 mm interna e 18 mm externa, corpo serifado de 10,5 pt sobre 15 pt e recuo inicial de 4,5 mm.
- **Manual técnico ou guia visual (210 × 280 mm):** duas colunas com medianiz de 7,5 mm, margens laterais de 20 mm e corpo de 9,5 pt sobre 15,6 pt de entrelinha, como este guia.
- **Livro didático ou manual científico (190 × 260 mm):** *coluna e meia*, com mancha principal de 110 mm junto à lombada e faixa lateral de 42 mm na margem externa reservada para definições, ícones, figuras e notas de consulta rápida.
- **Relatório executivo ou memória (A4, 210 × 297 mm):** uma coluna ampla com margens de 28 mm para leitura gerencial contínua ou duas colunas com medianiz de 9 mm quando predominam tabelas comparativas, indicadores visuais, anexos estatísticos e séries técnicas detalhadas.

Use qualquer uma dessas combinações como ponto de partida e refine margens e entrelinha em páginas reais.

## Paridade de páginas e fechamentos limpos

:index{term="paridade de páginas"}Em um livro impresso as páginas viajam frente a frente: **verso** (par, esquerda) e **recto** (ímpar, direita). Cada título controla sua regra `breakBefore.parity`:

- **`any`:** abre na página seguinte sem folhas de cortesia; útil em relatórios digitais.
- **`odd` ou `even`:** fixa o lado de abertura sem intercalar página em branco se a página seguinte já coincidir.
- **`always-odd`:** abre cada parte e capítulo em página ímpar deixando sempre uma página em branco à esquerda — a regra clássica deste guia.

:::callout{type="concept" title="Projetar por páginas duplas"}
Um leitor quase nunca vê uma página isolada: ele contempla duas páginas ao mesmo tempo. Ative a visualização em páginas duplas enfrentadas no Canvas e revise sempre o peso visual conjunto de cada abertura.
:::

## Expressar a geometria na configuração

Declarar essa arquitetura em `config.page` exige apenas algumas linhas em milímetros reais:

```json {title="geometria.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Combine essa base com `layout` e teste no **Folio 3D**.
