:::part{number="II" title="O ofício tipográfico" palette="band=#8f6408"}
4. A arte da linha e do parágrafo
5. A página, a grade e as colunas
6. Figuras, tabelas, boxes e notas
7. Arquitetura do livro e edições multilíngues
:::

# A arte da linha e do parágrafo {#tipografia lead="Um parágrafo de qualidade editorial nunca se quebra linha a linha. O Postext avalia o bloco inteiro de uma vez, pondera o ritmo do espaçamento, os hifens e as palavras soltas, e escolhe a combinação que oferece a textura mais serena ao olhar." summary="Algoritmo Knuth–Plass, hifenização, escritas do mundo, viúvas, listas e matemática"}

:index{term="mancha tipográfica"}A diferença entre uma página que convida a ler por horas e outra que cansa já no terceiro parágrafo costuma morar em algo que quase ninguém nomeia conscientemente: a **mancha tipográfica** (ou *cinza tipográfico*). Se você semicerrar os olhos diante de um bom livro impresso, cada coluna exibe uma textura cinza uniforme, sem fendas brancas serpenteando para baixo nem linhas sufocadas ao lado de outras frouxas demais.

Os navegadores e muitos editores de texto não alcançam essa uniformidade porque usam um algoritmo **guloso**: enchem a primeira linha com quantas palavras couberem, ajustam os espaços só daquela linha e avançam sem jamais olhar para trás. Quando uma palavra longa cai no começo da segunda linha, a primeira se estica de golpe e abre um vão incômodo.

## Como o Postext decide onde quebrar: Knuth–Plass

Para evitar esses saltos bruscos, o Postext implementa o algoritmo de **Donald Knuth e Michael Plass**:index{term="Knuth–Plass, algoritmo de"} (o mesmo que tornou lendária a composição do TeX). Em vez de decidir linha por linha, o motor modela o parágrafo inteiro como uma cadeia de três elementos básicos, ilustrados na :ref{id="knuth-plass-comparison"}:

- :index{term="caixas, colas e penalidades"}**Caixas:** palavras, sílabas ou fórmulas de largura fixa que não podem encolher.
- **Colas:** espaços entre palavras com largura natural e elasticidade medida para esticar ou comprimir suavemente conforme a densidade de cada frase, evitando fendas brancas ou linhas apertadas demais.
- **Penalidades:** possíveis pontos de quebra — como uma sílaba com hífen — que recebem um custo numérico conforme sejam mais ou menos desejáveis.

Com esse mapa, o motor calcula quanta deformação sofre cada linha candidata, classifica sua tensão em quatro graus (*apertada*, *normal*, *frouxa* e *muito frouxa*) e soma uma penalidade extra se dois hifens ocorrem em linhas seguidas ou se uma linha muito frouxa encosta em outra muito apertada. O custo global é obtido por programação dinâmica em microssegundos, escolhendo o caminho de menor demérito total para o parágrafo inteiro:

$$d = (1 + b + p)^2$$

Às vezes, sacrificar um milímetro na primeira linha permite que as quatro seguintes respirem com naturalidade e evita um rio branco no meio da coluna. Essa visão de conjunto é impossível linha a linha e explica por que um parágrafo composto no Postext logo lembra o de um livro impresso profissional.

:::callout{type="concept" title="Justificado ou alinhado à esquerda: ambos são otimizados"}
Embora costumemos associar Knuth–Plass ao texto justificado, o Postext também o aplica ao texto alinhado à esquerda (*em bandeira*). Em vez de deixar linhas longuíssimas seguidas de outras curtíssimas, o motor equilibra o contorno direito do parágrafo para uma silhueta harmoniosa e agradável de acompanhar.
:::

## Hifenização e dicionários linguísticos

Em colunas estreitas de 75 a 85 milímetros, justificar sem dividir palavras cria vazios inevitáveis. O Postext inclui os padrões de **hifenização**:index{term="hifenização"} de Liang prontos para uso em português, espanhol, catalão, inglês, francês, alemão, italiano, holandês e grego, além de suporte ao russo e a outros idiomas cirílicos.

Cada idioma aplica suas próprias regras ortotipográficas: quantos caracteres mínimos devem permanecer antes e depois do hífen (`leftmin` e `rightmin`), se palavras em maiúsculas ou palavras curtas podem ser divididas e qual penalidade cada hífen recebe frente ao espaçamento. Você também pode declarar exceções em um dicionário próprio do livro — útil para marcas, topônimos ou termos médicos — ou marcar um trecho curto em outro idioma com `:lang[…]{lang="en"}` para dividi-lo pelas regras daquela língua sem alterar o restante do capítulo.

## Órfãs, viúvas, linhas curtas e regras da casa

Além do espaçamento interno, há pequenos defeitos de fim de parágrafo e de quebra de coluna que denunciam uma diagramação descuidada e fatigam a vista. A :ref{id="widow-orphan-runt"} reúne os três clássicos que o Postext previne automaticamente em toda quebra de coluna:

- :index{term="órfãs e viúvas"}**Linha órfã:** a primeira linha de um parágrafo abandonada sozinha no pé de uma coluna enquanto o restante segue para a próxima.
- **Linha viúva:** a última linha de um parágrafo que cai isolada no topo de uma nova coluna.
- :index{term="linha curta (runt)"}**Linha curta (*runt*):** uma única palavra breve — ou um resto de menos de vinte caracteres — pendurado no final do parágrafo. Quando surge, o motor reavalia o parágrafo inteiro para ver se, recolhendo ligeiramente o espaçamento, absorve a palavra ou se convém trazer uma companheira da linha anterior sem comprometer a mancha tipográfica.

A esses controles somam-se as chamadas *regras da casa* da tradição editorial: **escadas de hifens** (evitar mais de duas ou três linhas consecutivas terminadas em hífen), **pilhas repetidas** (palavras idênticas empilhadas no início ou no fim de linhas vizinhas) e **largura mínima da última linha**. Cada regra pode ser configurada como *permitir*, *avisar em Verificações* ou *evitar ativamente*.

## Escritas do mundo: chinês, japonês e árabe

A tipografia profissional não termina no alfabeto latino. O Postext trata **chinês**, **japonês** e **árabe** como cidadãos de primeira classe, aplicando as normas nativas de cada tradição ao mudar `config.locale`:

- :index{term="furigana (ruby)"}:index{term="chinês e japonês (CJK)"}**Chinês e japonês (CJK):** nessas escritas cada ideograma ocupa um quadrado uniforme (*em*), não existem espaços entre palavras nem hifenização, e a pontuação obedece a regras rígidas de início e fim de linha (*kinsoku*), como mostra a :ref{id="cjk-composition"}. A região do idioma (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) ajusta automaticamente a compressão de sinais adjacentes (como o estilo *Kaiming*), a pontuação pendente no fim da linha (*burasagari*), as anotações *furigana* (`{kanji|leitura}`) e as marcas de ênfase (*boten*). Com `writingMode: "vertical-rl"`, o livro inteiro passa à composição vertical da direita para a esquerda e é encadernado pela borda direita.
- :index{term="kashida (árabe)"}:index{term="árabe (direita para esquerda)"}**Árabe e escritas da direita para a esquerda:** ao definir `locale: "ar"`, o motor inverte automaticamente o sentido de leitura, a ordem das colunas, as margens internas e a encadernação. Como as letras árabes se ligam entre si, nunca são divididas por hífen nem espaçadas entre caracteres; em vez disso, o motor justifica por alongamento caligráfico (*kashida*), preserva as vogais (*harakat*), substitui o itálico por negrito e respeita blocos latinos embutidos conforme o algoritmo bidirecional do Unicode.

## Ênfase, algarismos, listas e matemática vetorial

Os detalhes microtipográficos completam a qualidade de cada linha:

- **Famílias autênticas e algarismos:** itálico e negrito usam sempre fontes reais, nunca inclinações artificiais. Você pode escolher algarismos *de estilo antigo* (ideais para narrativa) ou *tabulares* (alinhados verticalmente, indispensáveis em colunas de preços e relatórios).
- **Listas ordenadas e com marcadores:** suportam até cinco níveis com marcador, numeração arábica, romana ou alfabética, recuo deslocado alinhado à grade e cor vinculada à paleta do livro.
- :index{term="matemática (MathJax)"}**Matemática de padrão acadêmico:** fórmulas em sintaxe LaTeX — como $e^{i\pi} + 1 = 0$ no meio de uma frase — são compostas com **MathJax como traçados vetoriais puros** em Canvas, HTML, PDF e EPUB. Equações em destaque assentam-se sobre a grade de linhas de base, suportam matrizes, frações complexas e definições por casos, preservando o texto acessível:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{se } x \ge 0 \\ -x & \text{se } x < 0 \end{cases}$$

:::callout{type="try"}
Abra **Design › Tipografia** no Sandbox e experimente desativar temporariamente *Quebra ótima de linhas* e *Evitar linhas curtas*. Repare em como mudam imediatamente o ritmo dos espaços e os finais de parágrafo nesta mesma página; depois volte a ativá-los para apreciar o contraste entre as duas colunas e ver os vãos irregulares desaparecerem.
:::

## Poesia, tabuladores e recuos com critério

Nem todo texto se compõe como prosa contínua. O Postext oferece recursos tipográficos dedicados a gêneros que pedem alinhamento deliberado sem jamais recorrer a fileiras de espaços:

- :index{term="poesia e verso"}**Verso e poesia (`:::verse`):** preserva exatamente cada quebra de verso, os recuos iniciais do original e as pausas entre estrofes. Com `keepStanzas: true` evita partir estrofes curtas (como haicais ou quartetos) entre páginas, e na poesia árabe clássica alinha automaticamente os hemistíquios separados por `||`.
- :index{term="tabuladores (:tab)"}**Tabuladores reais (`:tab`):** cardápios, elencos teatrais, tabelas de preços, critérios de prova ou formulários se resolvem com paradas de tabulação no estilo de parágrafo (`tabStops`), com alinhamento à esquerda, direita, centralizado ou decimal e linhas pontilhadas ou fios finos. No PDF etiquetado, esses pontos-guia são marcados como artefatos para que leitores de tela leiam diretamente «Capítulo 4, página 20».
- :index{term="números de linha"}**Números de linha na margem (`lineNumbers`):** em edições críticas, obras clássicas, textos jurídicos ou antologias poéticas, o motor numera automaticamente de cinco em cinco linhas na margem externa sem exigir nenhum número digitado no texto.

## Microtipografia: ajustes recomendados para começar

Ao projetar uma publicação nova em português do zero, estes parâmetros de `bodyText` garantem um resultado editorial sólido desde o primeiro rascunho:

1. **Ative a quebra ótima e a hifenização em português:** combinar a quebra pelo parágrafo inteiro (`optimalLineBreaking`) com a hifenização (`hyphenation` em `pt`) elimina quase todas as linhas frouxas e rios brancos.
2. **Escolha recuo ou espaço entre parágrafos, nunca ambos:** em livros e manuais, um recuo de primeira linha de 4 mm (`firstLineIndent`) sem espaço extra entre parágrafos preserva a continuidade do ritmo vertical.
3. **Proteja o fechamento dos parágrafos:** as opções `avoidWidows`, `avoidOrphans` e `avoidRunts` atuam coordenadas no loop de convergência sem exigir intervenção manual.
4. **Vincule cores de ênfase à paleta:** deixe `boldColor` e `italicColor` na tinta principal (`ink`) e reserve a cor da parte (`band`) para subtítulos, referências `:ref` e elementos de navegação, evitando páginas carregadas.
5. **Avalie a textura em página dupla:** reduza o zoom do Canvas para 50% para observar a *mancha tipográfica* global sem se distrair lendo palavras isoladas. Um bom parágrafo se reconhece de imediato pela regularidade das margens e pela ausência de canais verticais.

:::callout{type="concept" title="A boa tipografia não grita"}
O maior elogio a um ajuste tipográfico é ninguém notar que ele está ali: o leitor avança página após página sem tropeços visuais, enquanto o motor zela em silêncio por cada espaço, hífen e final de parágrafo.
:::

Dominada a arquitetura interna da linha e do parágrafo, o passo natural é construir o recipiente que os abriga: a página, suas margens espelhadas, a grade de linhas de base e o equilíbrio entre colunas, tema do próximo capítulo.
