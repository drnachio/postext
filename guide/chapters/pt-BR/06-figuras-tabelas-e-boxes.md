# Figuras, tabelas, boxes e notas {#boxes lead="Um livro vivo não é apenas um rio de parágrafos. Ao redor do texto principal convivem diagramas vetoriais, tabelas que cruzam páginas, boxes com identidade própria, marcas em linha, notas de rodapé e um índice remissivo que lembra cada termo." summary="Flutuantes, áreas seguras, tabelas, vetores SVG, boxes, chips, notas e índice"}

Tudo o que acompanha o texto corrido sem ser mais um parágrafo — ilustrações, fotografias, gráficos SVG, tabelas de dados e vídeos — recebe no Postext o nome de **recurso**. Separar os recursos do texto em Markdown traz uma vantagem imediata: você define uma única vez a imagem, o texto alternativo, a legenda e o estilo de posicionamento, e deixa que o motor os numere e posicione no melhor espaço disponível.

## Como flutuam as figuras (sem nunca perder o fio)

:index{term="flutuantes"}Quando você cita uma ilustração com `:ref{id="…"}` — como fazemos aqui com a :ref{id="float-placement-safezone"} —, o motor imprime automaticamente o rótulo numerado (*Figura 6.1*) e procura o primeiro espaço válido **após** aquela menção, seguindo a ordem rigorosa ilustrada na própria figura: primeiro o pé da mesma coluna, depois o topo e o pé da coluna seguinte e, para peças largas (`span: "page"`), o topo ou o pé da página seguinte.

Quatro princípios garantem que um flutuante jamais confunda o leitor:

- **Nunca aparece antes de sua citação** nem é encolhido desproporcionalmente para caber à força em um espaço minúsculo.
- **Preserva a ordem dentro de cada sequência:** a Figura 6.2 nunca sairá antes da Figura 6.1, mas uma tabela aguardando lugar não trava a passagem das figuras.
- **Não escapa do capítulo:** aberturas de capítulo e folhas de rosto de parte atuam como barreiras firmes.
- **Alinha-se à grade de linhas de base:** tanto faixas superiores quanto legendas de figuras inferiores repousam em registro com o texto vizinho.

:index{term="contorno de texto"}:index{term="área segura (safeArea)"}:index{term="lâminas (plate)"}Os campos de posicionamento disponíveis estão resumidos na :ref{id="placement-options"}. Além de flutuar, uma fotografia pode ser declarada como **lâmina** (`plate: true` ou `plate: "bleed"` para preencher a página sangrada sem cabeços nem fólios), pode fazer o texto contornar sua caixa ou até sua silhueta recortada (`wrap: "contour"`), e pode definir uma **área segura** (`safeArea`): um retângulo protegido que permite ao motor aparar alguns milímetros de céu ou borda para equilibrar uma coluna sem nunca cortar o motivo principal.

## Vetores nítidos, tabelas divididas e vídeos com QR

:index{term="figuras vetoriais SVG"}Os diagramas **SVG** são desenhados como vetores nativos em Canvas, HTML e PDF: curvas de Bézier, traços finíssimos, transparências e máscaras de recorte preservam nitidez infinita ao ampliar o PDF, como comprovam :ref{id="vector-rosette"}, :ref{id="vector-chart"} e :ref{id="vector-clip"}. Melhor ainda: o texto dentro de um SVG continua sendo texto real com fontes incorporadas, selecionável e pesquisável no PDF, e traduzível em cada idioma do livro sem reabrir um programa de ilustração. Para impressão em uma única tinta, um ajuste recolore todos os diagramas em tons de uma só cor segundo sua luminância.

:index{term="tabelas!cabeçalho repetido"}:index{term="tabelas divididas"}As **tabelas** funcionam como recursos estruturados com cabeçalhos repetíveis, células mescladas, alinhamentos e estilos globais. Se uma tabela ultrapassa a altura da página, o Postext a divide automaticamente entre páginas repetindo as linhas de cabeçalho, acrescentando *(cont.)* à legenda, encerrando cada trecho com aviso de *Continua* e evitando cortar jamais pelo meio de células mescladas.

:index{term="vídeos com QR"}Os **vídeos** comportam-se como mais um recurso com numeração própria (*Vídeo 1.1*). Na visualização HTML, no EPUB e sobre a própria página 3D do Folio são reproduzidos diretamente; ao gerar o PDF impresso, o Postext compõe o quadro de capa com ícone de reprodução e código QR que abre o vídeo a partir do papel.

## Boxes, aninhamento e marcas na linha

Para destacar definições, avisos ou apartes visuais, o Postext usa blocos `:::callout`:index{term="boxes"} com `type="…"`. A configuração define estilos reutilizáveis — este guia usa *Experimente*, *Ideia-chave*, *No Markdown*, *Nota técnica*, *Citação em destaque*, *Aparte* e *Em números* — controlando fundo, fio, faixa lateral ou superior, cantos, tipografia e se permanecem no fluxo ou flutuam ao pé da coluna.

:index{term="boxes!aninhados"}Um boxe pode inclusive **ser aninhado dentro de outro** para combinar contextos — por exemplo, uma instrução prática dentro de uma nota técnica — ou trazer colunas equilibradas em seu interior com `:::columns`:

:::callout{type="note" title="Dois boxes em um mesmo bloco"}
Este boxe externo é uma *Nota técnica* com `keepTogether: true`, por isso viaja junto com o boxe interno como uma unidade indivisível.

:::callout{type="try"}
No painel **Texto**, localize este bloco e apague a linha `:::` que fecha o boxe interno. O painel **Verificações** apontará imediatamente o bloco sem fechamento.
:::

Após o boxe interno, o externo retoma seu estilo original sem perder coerência.
:::

Quando um comentário não precisa cortar a leitura principal, basta definir `placement` como `"bottom"` ou `"top"` para que flutue como uma figura até a borda da coluna, exatamente como o boxe com fio dourado que você vê no pé.

:index{term="boxes!flutuantes"}:::callout{type="aside" placement="bottom" title="Boxe flutuante com marcador"}
Este estilo *Aparte* troca o fundo sólido por uma coluna estreita com um ponto e um fio dourado vertical (`marker`), e flutua para o pé da coluna sem quebrar a frase que o precede.
:::

:index{term="chips e amostras (:chip)"}Na mesma linha de texto você também conta com microcomponentes editoriais: a marca `:chip` desenha teclas como :chip[Esc] ou estados como :chip[ativo]{style="state"} (com `style="state"`), `:mark` cria um :mark[destaque sutil] e `:swatch` insere uma amostra de cor :swatch{color="#1f7a6d"} no meio da frase.

## Notas de rodapé e índice remissivo automático

As **notas de rodapé**:index{term="notas de rodapé"} são escritas com `[^id]` logo após a palavra anotada[^nota-exemplo] e definidas em qualquer ponto do capítulo como `[^id]: texto`. O Postext as numera automaticamente em ordem de leitura — por capítulo, no livro inteiro ou reiniciando a cada página —, as posiciona sob um fio curto no pé da mesma coluna em que nasce a chamada e garante que chamada e nota jamais se separem em páginas distintas.[^nota-equilibrio] Se preferir reuni-las ao final do capítulo, basta mudar `footnotes.placement` para `'chapterEnd'`.

[^nota-exemplo]: Esta é uma nota real no pé da coluna, definida mais abaixo no Markdown e numerada automaticamente pelo motor.

[^nota-equilibrio]: Ao equilibrar colunas, o Postext desconta a altura exata das notas de rodapé para que a página continue terminando nivelada.

Por fim, o **índice remissivo**:index{term="índice remissivo"} é alimentado por marcas escritas exatamente onde você explica cada termo: `:index[termo]` imprime a palavra e a registra, enquanto `:index{term="PDF!acessível"}` cria uma subentrada silenciosa sem alterar a frase. No fim do livro, a diretiva `:::index` ordena todas as entradas segundo o alfabeto do idioma, agrupa intervalos de páginas consecutivas e transforma cada fólio em um link clicável no PDF.

## Tabelas avançadas e tipos de recurso próprios

As tabelas do Postext aceitam muito mais do que linhas de texto simples. Cada célula pode conter Markdown em linha, múltiplos parágrafos, listas curtas, cor de fundo própria — por exemplo, para realçar totais ou códigos cromáticos — e até uma pequena imagem ou ícone. O estilo global `tableStyle` controla tipografias, preenchimento de cabeçalho, espaçamento interno e traçado de fios (`grid`, `horizontal`, `outer` ou `none`), e o editor do Sandbox permite transpor linhas e colunas em um só clique.

Além das sequências predefinidas (*Figura*, *Tabela* e *Vídeo*), você pode declarar quantos **tipos de recurso próprios**:index{term="recursos!tipos próprios"} sua obra exigir — *Mapa*, *Lâmina*, *Gráfico*, *Documento* ou *Exemplo*. Cada tipo define nome singular e plural, prefixo abreviado nas citações (`Map.`), modelo de numeração (`{h1}.{n}` ou sequencial no livro todo), estilo de legenda e posicionamento padrão.

## Boxes com design próprio e referências cruzadas

:index{term="boxes!com design próprio"}Quando um boxe exige posicionamento gráfico sob medida — por exemplo, uma ficha de personagem, um cartão com dois valores lado a lado ou um rótulo sobre um traçado —, o estilo do boxe pode levar seu próprio **design (`design` + `setsContent: true`)**. Nesse design, os marcadores `{boxText}`, `{boxText.1}` e `{boxText.2}` leem cada parágrafo do bloco `:::callout` e o desenham na posição exata sem mover uma única palavra do Markdown para a configuração.

Para orientar o leitor em obras extensas, combine marcas de índice com atributos avançados: `main` destaca em negrito a página em que um conceito é definido, `range="start"` e `range="end"` assinalam um trecho que cruza várias páginas (por exemplo, *28–31*), e `see` ou `seealso` geram automaticamente remissões (*veja também…*). Assim o índice remissivo cresce de forma orgânica ao ritmo do manuscrito.

:::callout{type="concept" title="Uma só fonte para notas, legendas e índice"}
Nada se desalinha ao reescrever um capítulo: se você mover uma seção do capítulo 6 para o capítulo 3, o Postext renumera as figuras, transfere suas notas de rodapé e recalcula cada entrada do índice remissivo na mesma passada.
:::

## Legendas, créditos, texto alternativo e masters PDF

A legenda de uma figura ou tabela vai muito além de uma linha solta sob o quadro. No Postext, `captionStyle` define a distância exata em relação ao recurso, o estilo do prefixo (*Figura 6.1* em negrito e na cor da parte) e o formato da linha de **nota ou crédito** (`note`), pensada para informar a fonte de dados, a autoria de uma foto ou a licença Creative Commons em corpo menor e tom neutro.

:index{term="master PDF (pdfFile)"}Se você já dispõe de um diagrama complexo do Adobe Illustrator ou de uma planta técnica em PDF vetorial com tintas CMYK ou fontes especiais, pode anexá-lo ao recurso como **master de impressão (`pdfFile`)**: na visualização web aparece a versão leve em SVG ou PNG, mas ao gerar o PDF final o Postext incorpora diretamente o master vetorial original sem perda alguma.

## Boas práticas para imagens e boxes em produção

Para manter seus capítulos ilustrados leves, acessíveis e equilibrados:

- **Escolha a largura com intenção:** reserve `span: "page"` para diagramas panorâmicos e tabelas com muitas colunas, e use `span: "column"` para gráficos compactos ou comparativos curtos.
- **Declare `width` e `height` em bitmaps:** conhecer a proporção exata já no manifesto permite reservar o espaço sem saltos antes mesmo de decodificar a imagem.
- **Não sobrecarregue os boxes:** um bom boxe destaca uma ideia em quatro a oito linhas; se crescer além de meia coluna, considere ativar `keepTogether: false` para que se parta de forma limpa entre colunas deixando ao menos duas linhas de cada lado.

:::callout{type="try"}
Clique sobre a legenda de qualquer um dos três diagramas vetoriais deste capítulo no Canvas do Sandbox, altere seu posicionamento no painel **Recursos** de `auto` para `top` e observe a página se reequilibrar no instante.
:::

Com figuras, tabelas, boxes, notas e índice trabalhando em sintonia a partir de uma única fonte, o passo seguinte é escalar essas regras para livros inteiros divididos em partes e publicados em vários idiomas e escritas.
