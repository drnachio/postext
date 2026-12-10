:::part{number="III" title="Além do texto corrido" palette="band=#1f7a6d"}
8. Páginas compostas: modelos e quadros
9. Quadrinhos, partituras e exercícios interativos
:::

# Páginas compostas: modelos e quadros {#composed lead="Nem toda página é um rio contínuo de colunas. Livros didáticos, fichas técnicas, infográficos e catálogos são desenhados com quadros precisos onde cada peça tem lugar certo. O Postext guarda a estrutura em um modelo e as palavras no Markdown." summary="Modelos de página, quadros nomeados, cascata de estouro, páginas duplas e mapas"}

Nos capítulos anteriores trabalhamos com páginas de **fluxo contínuo**: você escreve parágrafos e deixa o motor distribuí-los por colunas e páginas uma após a outra. Contudo, uma fatia enorme do mercado editorial funciona ao contrário. Pense em uma página dupla de livro didático, em uma ficha de consulta rápida, em um infográfico de revista ou em um catálogo de produtos: primeiro se desenha a arquitetura visual da página — uma faixa de título, uma grade de cartões, uma coluna lateral de dados, um mapa com rótulos — e depois cada espaço é preenchido com seu conteúdo.

O Postext resolve esse universo com as **páginas compostas**:index{term="páginas compostas"}, respeitando a mesma regra de ouro que rege todo o motor: **nenhuma palavra vive no modelo**; posições, tamanhos e caixas moram na configuração, enquanto texto, figuras e rótulos moram sempre no Markdown de cada capítulo do livro.

## Modelos de página, quadros e grupos

:index{term="modelos de página"}Um **modelo de página** é definido em `pageTemplates` na configuração e atua como a planta arquitetônica de um tipo de página (nunca de uma página individual). Como ilustra a :ref{id="composed-template-flow"}, cada modelo reúne três ingredientes:

1. **Quadros (`frames`):** retângulos identificados por um nome semântico (`title`, `lead`, `card`, `key`) com largura, altura mínima ou fixa e estilo herdado dos `calloutStyles` do livro. Assim, se você alterar a borda ou a tipografia do cartão nos estilos de boxe, todas as páginas que usam aquele modelo se atualizam de uma vez.
2. :index{term="quadros e grades"}**Grupos e grades (`groups`):** permitem empilhar quadros na vertical, alinhá-los em linha ou repartir uma série de cartões em uma **grade (`grid`)** repetível (`repeat`). Se um cartão cresce porque o texto traduzido é mais longo, os quadros abaixo se deslocam automaticamente com ele sem jamais se sobrepor.
3. **Decoração (`decoration`):** faixas de cor, fios, fundos geométricos e conectores vetoriais desenhados depois que os quadros assumem seu tamanho final, de modo que uma linha ou um sombreado pode se apoiar na borda inferior de um quadro variável e se adaptar sozinho a qualquer tradução ou ampliação futura do texto.

:index{term="herança de modelos (extends)"}Além disso, modelos aceitam **herança (`extends`)** e **variantes** para página par e ímpar: quando dois tipos de página diferem apenas em uma coluna ou cor de fundo, o segundo herda o primeiro e declara somente a diferença.

## Como preencher um modelo pelo Markdown

No capítulo, uma página composta abre com quatro dois-pontos (`::::page{template="sheet"}`) e fecha com outros quatro (`::::`). Dentro do bloco, cada contêiner `:::frame{slot="…"}` envia seu conteúdo ao quadro correspondente, mantendo o texto limpo e editável sem coordenadas manuais nem estilos embutidos:

:::callout{type="syntax" title="Anatomia de uma página composta" placement="top"}
```markdown
::::page{template="sheet"}
## Postext em uma página

Breve introdução no quadro de fluxo.

:::frame{slot="card" label="Escrever"}
Markdown enriquecido e diretivas.
:::

:::frame{slot="key" label="Atalhos"}
Tecle :chip[Cmd+K] para pesquisar.
:::
::::
```
:::

Um detalhe crucial para a acessibilidade: a ordem em que leitores de tela, PDF/UA e EPUB fluido percorrem a página é a **ordem em que os blocos aparecem no Markdown**, não a ordem em que as caixas são desenhadas na tela. Assim a leitura digital preserva sempre o sentido lógico do autor.

## O que acontece quando o texto não cabe

:index{term="cascata de estouro"}Na edição real — e sobretudo ao traduzir para idiomas mais extensos — o texto quase nunca cabe de primeira em um quadro fechado. Em vez de cortar palavras às cegas ou atropelar a caixa ao lado, o Postext executa a **cascata de quatro passos** mostrada na :ref{id="overflow-cascade"} e para no primeiro que resolve o problema:

1. **Cresce e empurra:** se o quadro tem altura automática, ele se alonga e empurra de modo ordenado os quadros que dependem dele.
2. **Cede espaço flexível:** quadros marcados como flexíveis cedem margem ou preenchimento interno para absorver o excesso.
3. **Ajuste fino (`fit`):** se o quadro autoriza, o motor compõe o texto ou a imagem ligeiramente mais justa dentro dos limites tipográficos permitidos.
4. **Continuação e aviso:** se nada bastar, o texto flui automaticamente para um quadro encadeado ou para uma página de continuação (com aviso automático como *Continua na página…*) e registra o ocorrido no painel **Verificações** com um **registro de recomposição** detalhando cada deslocamento feito.

## Páginas duplas, conectores e mapas rotulados

As páginas compostas não param em uma folha isolada:

- :index{term="páginas duplas compostas"}**Páginas duplas compostas:** um modelo pode abranger duas páginas enfrentadas como superfície contínua para linhas do tempo, mapas panorâmicos ou aberturas de revista, definindo quais elementos cruzam a dobra e quais respeitam a medianiz.
- :index{term="conectores dinâmicos"}**Conectores dinâmicos (`connectors`):** linhas retas, cotovelos ortogonais ou árvores que ligam dois quadros — ou um quadro a um ponto exato de uma foto — e permanecem conectados mesmo quando o texto altera a altura das caixas.
- :index{term="mapas rotulados"}**Mapas e diagramas com rótulos vivos (`:::figure` + `::label`):** a ilustração é guardada sem texto e cada nome geográfico ou peça anatômica é escrito no Markdown ancorado a coordenadas normalizadas da imagem, com linhas-guia e detecção automática de sobreposição. Traduzir um mapa inteiro resume-se a traduzir suas linhas `::label`, sem abrir novamente nenhum editor vetorial.

## Editar modelos visualmente no Sandbox

Embora você possa escrever um modelo em código ou gerá-lo por script, o Sandbox traz um **modo Design** interativo: ao ativá-lo sobre uma página composta, surgem a grade, as margens e os limites de cada quadro. Você pode selecionar uma caixa, movê-la ou redimensioná-la com o mouse enquanto suas coordenadas são gravadas em milímetros, escolhendo se a mudança vale para todas as páginas daquele modelo ou cria uma variante herdada apenas para a página atual.

A página seguinte é um exemplo real: foi composta com o modelo `sheet` definido na configuração deste próprio guia e preenchida diretamente pelas últimas linhas deste capítulo.

## Testes de estresse (+30%) e verificação automática

Em projetos com dezenas de páginas compostas — como um livro didático de ciências ou um catálogo multilíngue — convém verificar se nenhum quadro se sobrepõe nem transborda quando o texto é editado ou traduzido para um idioma mais extenso.

O ecossistema do Postext automatiza essa auditoria com verificações dedicadas integradas em `postext check` e no script `composed_check.py`:

- :index{term="estouros (frameOverflow)"}**`frameOverflow` e `frameCovered`:** sinalizam de imediato se um quadro transborda seu espaço ou se uma caixa fica parcialmente coberta por outra (informando em milímetros exatos o quanto deslocá-la).
- **`labelOverlap` e `labelOverflow`:** conferem em cada idioma se os rótulos de mapas e diagramas não se sobrepõem nem saem da área da ilustração.
- :index{term="teste de estresse (--stress)"}**Ordem de leitura e teste de estresse (`--stress 1.3`):** verificam se o HTML e o PDF etiquetado seguem fielmente a ordem do Markdown e simulam um alongamento de 30% em todos os textos para expor fragilidades antes de traduzir.

:::callout{type="try"}
Vá à página seguinte (*Postext em uma página*), ative o modo **Design** na visualização do Sandbox e selecione qualquer um dos seis cartões. Veja como você pode inspecionar a grade de 3 colunas e editar o texto de um cartão no painel **Texto**, observando a ficha se adaptar no mesmo instante.
:::

## Quando escolher fluxo contínuo ou página composta

Você pode combinar ambos os modelos no mesmo livro sem atritos: use **fluxo contínuo** para capítulos narrativos, ensaios e explicações extensas em que o texto corre livremente entre páginas, e reserve **páginas compostas** (`::::page`) para lâminas de abertura, fichas técnicas, infográficos, mapas rotulados ou páginas de revisão escolar cuja arquitetura espacial faz parte da mensagem.

Uma boa regra prática é perguntar se o leitor perderia compreensão caso duas caixas acabassem em folhas separadas. Se a resposta for sim, um modelo com quadros e grades protege essa relação visual contra edições futuras e traduções mais longas, preservando ao mesmo tempo a tipografia, a paleta viva e a ordem de leitura acessível do restante da obra.

Na página ímpar ao lado você vê o resultado real: o modelo `sheet` definido na configuração deste guia compõe os seis cartões e a faixa inferior diretamente a partir do Markdown que encerra este capítulo.

::::page{template="sheet"}

## Postext em uma página

Um livro no Postext nasce de duas peças separadas: conteúdo limpo em Markdown enriquecido e um design declarativo na configuração. Altere qualquer uma delas e todas as páginas, referências e índices se recompõem em uma fração de segundo.

:::frame{slot="card" label="1 · Escrever"}
Redija em **Markdown enriquecido** no seu editor ou no painel *Texto* do Sandbox.

Use títulos semânticos (`#`, `##`), referências `:ref` para figuras e tabelas, boxes `:::callout`, notas `[^1]`, fórmulas `$…$`, código, quadrinhos `:::strip`, partituras `abc` e exercícios `:::exercise`.

O texto nunca declara milímetros: expressa apenas significado.
:::

:::frame{slot="card" label="2 · Projetar"}
Descreva a estética do livro na **configuração** ou nos painéis de *Design*.

Controle formato, margens espelhadas, grade de linhas de base, colunas, fontes, tintas especiais, capitulares, aberturas de parte, boxes e modelos de páginas compostas.

Salve qualquer estilo como design reutilizável para toda uma coleção.
:::

:::frame{slot="card" label="3 · Compor"}
O motor analisa o texto, mede sobre **canvas sem tocar no DOM** (300–600× mais rápido) e quebra parágrafos inteiros em WebAssembly com **Knuth–Plass**.

Sete passadas em loop equilibram colunas, evitam órfãs, viúvas e linhas curtas, posicionam flutuantes após sua citação e geram a **Árvore Virtual do Documento (VDT)**.
:::

:::frame{slot="card" label="4 · Verificar"}
O painel **Verificações** e `postext check` auditam todo o livro enquanto você escreve.

Detectam referências quebradas, contraste insuficiente (WCAG AA/AAA), fotos abaixo de 300 dpi, glifos ausentes, estouros em quadros e texto inserido na configuração.

Um clique em cada aviso leva à linha exata do Markdown.
:::

:::frame{slot="card" label="5 · Publicar"}
De um único cálculo nascem **cinco saídas** sempre sincronizadas:

- **Canvas e Folio 3D:** visualização ao vivo e livro físico com papel real.
- **HTML:** leitura web com vídeos e exercícios interativos.
- **PDF e PDF/X:** documento PDF/UA ou folhas CMYK para gráfica.
- **EPUB 3 e SCORM:** livro fixo ou fluido e cursos no Moodle.
:::

:::frame{slot="card" label="6 · Automatizar"}
O projeto inteiro viaja em um único arquivo aberto **`.postext`** com capítulos, configuração, recursos e fontes.

Compile com `postext build --watch`, integre com **Word (`.docx`)** e **InDesign (`.idml`)**, incorpore o visualizador React ou adapte livros com agentes de IA via **WebMCP** e `postext-port`.
:::

:::frame{slot="key" label="Atalhos e pista de leitura"}
Esta ficha inteira é uma **página composta real** (`::::page{template="sheet"}`): sua faixa superior, a grade de 3×2 cartões e esta faixa vivem no modelo `sheet`, e as palavras no Markdown do capítulo 8. No Sandbox, tecle :chip[Cmd+F] / :chip[Ctrl+F] para buscar, :chip[Cmd+Z] para desfazer e :chip[Esc] para fechar janelas.
:::

::::
