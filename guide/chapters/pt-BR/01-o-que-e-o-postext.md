:::part{number="I" title="Fundamentos" palette="band=#2b4acb"}
1. O que é o Postext e por que existe
2. Como o motor pensa
3. Escrever em Markdown editorial
:::

# O que é o Postext e por que existe {#por-que lead="Durante cinco séculos a imprensa aperfeiçoou a arte de compor páginas legíveis; a web, por outro lado, nasceu para exibir interfaces flexíveis. O Postext constrói a ponte entre esses dois mundos: transforma texto em Markdown em livros, revistas e manuais com rigor editorial." summary="A diferença entre projetar uma interface web e compor um livro, e como o Postext a resolve"}

O Postext é um **motor de diagramação editorial de código aberto** que leva o ofício clássico da tipografia ao navegador e à linha de comando. Sua premissa é direta e libertadora: você escreve o conteúdo em Markdown enriquecido:index{term="Markdown enriquecido"}, define o aspecto visual por meio de um objeto de configuração:index{term="configuração"} e o motor calcula a geometria exata de cada página em unidades reais — milímetros e pontos tipográficos.

A partir desse único cálculo, o Postext gera quatro saídas coerentes entre si: uma visualização interativa em canvas, uma edição em HTML para leitura web, um PDF pronto para gráfica e um livro digital EPUB 3. O que você vê enquanto edita na tela coincide linha por linha, quebra por quebra e margem por margem com o que seguirá para a impressão.

Este próprio manual é a melhor demonstração. Ninguém arrastou uma figura manualmente até um canto nem digitou os números de página do sumário. As aberturas de parte em cinco cores, as capitulares que inauguram cada capítulo, os cabeços vivos, os diagramas vetoriais, a tira de quadrinhos, a partitura e os exercícios interativos nascem de um único arquivo aberto `.postext`.

:::callout{type="try" placement="top"}
Abra o painel **Texto** do Sandbox, selecione este primeiro capítulo e acrescente ou apague uma frase neste parágrafo. Observe como a página se recompõe em milissegundos, as colunas voltam a se nivelar no pé e todos os números do sumário se atualizam sem que você precise tocar em nada.
:::

Se preferir uma visão rápida antes de mergulhar nos detalhes, :ref{id="postext-showreel"} resume em dois minutos como o motor trabalha e o que ele produz. Na visualização Folio 3D o vídeo é reproduzido sobre o próprio papel; na versão impressa, basta escanear o código QR.

Tudo o que você verá ao longo destas páginas — de um romance simples a manuais técnicos, revistas, quadrinhos ou cursos interativos — obedece sempre à mesma disciplina: texto limpo de um lado, regras tipográficas declarativas do outro.

## Dois ofícios distintos: projetar interfaces e compor páginas

:index{term="CSS e layout editorial"}O CSS moderno é extraordinário para construir aplicações web. Flexbox, Grid e container queries permitem criar painéis, formulários e layouts que se adaptam com fluidez a qualquer tela. Contudo, projetar uma aplicação e compor um livro são problemas de naturezas distintas, como resume visualmente a :ref{id="web-vs-editorial"}.

Em uma interface web, a janela manda: o leitor rola o conteúdo sem início nem fim fixos e cada componente responde localmente ao seu contêiner. Em uma publicação editorial, ao contrário, **a página tem limites físicos**. Cada folha possui um formato fechado, margens que respeitam a lombada e o corte, e uma sequência de colunas onde texto, imagens e notas precisam conviver sem se atropelar.

:::callout{type="concept" title="A regra de ouro do layout editorial"}
Em um livro, nenhuma decisão é local. Mover uma figura três linhas para baixo altera o equilíbrio da coluna, desloca uma nota de rodapé, muda a quebra de página e atualiza o índice remissivo vinte folhas mais atrás.
:::

Quando tentamos diagramar livros, manuais ou relatórios extensos usando apenas CSS, esbarramos em lacunas estruturais que a :ref{id="feature-comparison"} sintetiza ponto a ponto:

1. **Colunas equilibradas que conhecem seu conteúdo.** A distribuição em colunas do CSS reparte linhas sem saber se há um título órfão, uma figura flutuante aguardando espaço ou uma margem superior que poderia ser absorvida para que ambas as colunas terminem niveladas.
2. **Quebra de linhas pelo parágrafo inteiro.** O navegador quebra cada linha de forma gulosa: enche a primeira e passa à seguinte sem olhar para trás. Um tipógrafo profissional avalia o parágrafo completo para distribuir o espaço com homogeneidade e evitar rios brancos.
3. **Controle real de órfãs, viúvas e linhas curtas.** Deixar a primeira ou a última linha de um parágrafo isolada em uma quebra de coluna interrompe a leitura, e deixar uma palavra curta sozinha na última linha (uma *linha curta* ou *runt*) prejudica o fechamento do parágrafo.
4. **Grade de linhas de base compartilhada.** Em qualquer publicação bem editada, as linhas da coluna esquerda e da direita descansam exatamente na mesma altura, de modo que as páginas conversem em harmonia através da medianiz e do papel.
5. **Aparato editorial completo.** Cabeços que mudam a cada capítulo, fólios em numeração romana ou arábica, capítulos que abrem sempre em página par ou ímpar, notas ancoradas à coluna que as cita e sumários automáticos com fólios exatos. Assim, mesmo quando você insere um capítulo inteiro no início do livro, toda a estrutura de fólios, cabeços e índices se reajusta na hora sem perder coerência nem exigir repaginação manual.

:::callout{type="quote" placement="top"}
_O layout editorial é um problema de equilíbrio global. O navegador recebeu uma ótima linguagem para descrever caixas, mas nunca o motor para equilibrar um livro inteiro._
:::

## O que ele resolve diante das ferramentas clássicas

:index{term="InDesign (.idml)"}É natural perguntar por que não usar simplesmente um editor de texto, o Adobe InDesign ou o LaTeX. Cada uma dessas ferramentas cumpre muito bem seu papel, mas nasceu em outra época e sob premissas distantes da web moderna, como compara a :ref{id="tools-comparison"}.

- **Editores de texto** facilitam a redação, mas têm controle tipográfico limitado e qualquer alteração de tamanho em um capítulo desloca figuras, tabelas e quebras de página sem critério estável.
- **Adobe InDesign** continua sendo o padrão dos estúdios de editoração, mas exige trabalho manual página a página, depende de arquivos proprietários de desktop e não pode ser incorporado a uma aplicação web nem automatizado facilmente em um fluxo de código.
- **LaTeX** entrega composição matemática e acadêmica admirável, mas sua sintaxe é árida para autores não técnicos, seu ambiente de compilação vive fora do navegador e seus modelos visuais são difíceis de personalizar e compartilhar em equipe.

O Postext reúne o melhor dos dois mundos: incorpora as regras editoriais que consagraram o TeX e a editoração profissional, mas faz isso como uma **biblioteca leve em JavaScript e WebAssembly** que roda no navegador, no Node, no Bun ou em um único executável de linha de comando.

## Cinco séculos de ofício dentro de um motor moderno

As normas aplicadas pelo Postext não são caprichos técnicos: reúnem séculos de experiência leitora. Sabemos que o olho humano lê com mais conforto linhas de 45 a 75 caracteres — por isso este manual usa duas colunas em vez de linhas atravessando os 170 milímetros da página. Sabemos também que o texto justificado pede uma mancha cinza uniforme, sem fendas verticais, e que uma ilustração deve aparecer sempre *depois* da frase que a menciona, nunca antes.

Por gerações, os tipógrafos aplicaram essas regras à mão na oficina. Em 1978, Donald Knuth levou a quebra ótima de parágrafos ao software com o TeX. O Postext recolhe esse legado e estende essa automação ao livro inteiro: das referências e tabelas divididas entre páginas aos quadrinhos, partituras musicais, exercícios educativos e pré-impressão profissional em PDF/X.

## Como aproveitar este guia e para quem ele foi escrito

Este guia está organizado em **cinco partes progressivas** para que você avance no seu ritmo:

- **Parte I · Fundamentos** explica por que o Postext existe, como funciona seu pipeline interno e como escrever conteúdo em seu Markdown enriquecido. Ao final do capítulo 3 você já saberá redigir documentos completos.
- **Parte II · O ofício tipográfico** percorre a composição do menor ao maior detalhe: linha e parágrafo, grade e colunas, figuras e boxes, e arquitetura de livros multilíngues.
- **Parte III · Além do texto corrido** mostra com exemplos reais as páginas compostas por modelos, quadrinhos letreirados pelo motor, partituras musicais e exercícios corrigíveis.
- **Parte IV · Da tela à gráfica** cobre o Sandbox interativo, as saídas digitais, a pré-impressão profissional, a visualização 3D Folio e a automação com CLI, Word, InDesign e agentes de IA.
- **Parte V · Integração e desenvolvimento** orienta equipes de engenharia a incorporar o `postext-viewer`, consultar geometria UTF-16, preservar âncoras e marcas após revisões, editar na página e implantar em Node e em produção.

Se você integra uma **editora**, poderá manter um único original para gráfica, web e EPUB. Se cria **cursos ou documentação técnica**, terá fórmulas, código, tabelas e exercícios sem brigar com a paginação. Se é **desenvolvedor**, integrará composição profissional com poucas linhas de código. E se é **designer**, descreverá o estilo uma única vez e o verá cumprido com fidelidade em centenas de páginas.

:::callout{type="note" title="O que o Postext não pretende ser"}
O Postext não substitui o CSS na construção de interfaces nem pretende ser uma prancheta de desenho livre onde se arrasta cada caixa à mão. Sua força está em separar com clareza o **conteúdo** (que vive no Markdown) da **forma** (que vive na configuração), para que qualquer mudança se propague sem esforço pelo livro inteiro.
:::

## O que você precisa para começar hoje mesmo

Não é necessário instalar programas pesados nem configurar um ambiente de compilação para criar seu primeiro livro. Há duas portas de entrada imediatas, conforme a forma como prefere trabalhar:

- **No navegador:** abra **postext.dev**, entre no Sandbox e comece a editar este próprio guia ou crie um livro em branco no painel **Livros**. Tudo é salvo localmente na sua máquina e você pode exportar PDF, EPUB ou `.postext` sem cadastro.
- **No terminal:** instale o executável único `postext` (ou use `npx postext-cli`) para compilar pastas de capítulos Markdown em menos de um segundo, acompanhar alterações ao vivo com `--watch` ou integrar a geração de livros ao seu repositório Git.

Além disso, qualquer projeto iniciado no navegador pode ser baixado como arquivo aberto `.postext`, versionado no Git no seu editor preferido e reaberto no Sandbox quando quiser refinar o design.

## O que você vai dominar ao concluir este livro

Ao fechar a última página você saberá redigir manuscritos limpos em Markdown enriquecido, escolher uma geometria de página equilibrada, controlar flutuantes, tabelas, páginas compostas, quadrinhos e exercícios, e preparar arquivos prontos tanto para leitura digital (HTML e EPUB 3) quanto para gráfica profissional em PDF/X.

Se também integrar o Postext em uma aplicação web ou servidor, dominará o visualizador interativo, a tradução entre intervalos UTF-16 e pixels, as âncoras resistentes a revisões, a edição direta na página e os requisitos de desempenho e segurança.

No capítulo seguinte abrimos o capô do motor para ver passo a passo como ele transforma texto puro e configuração declarativa em uma árvore geométrica determinística que alimenta com a mesma precisão a tela, a web e a gráfica.
