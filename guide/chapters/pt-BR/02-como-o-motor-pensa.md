# Como o motor pensa {#engine lead="Entram texto em Markdown e uma configuração de design; sai uma árvore virtual em que cada letra, figura e fio tem coordenadas exatas em milímetros. No meio, um pipeline veloz que mede sem tocar no DOM e converge em milissegundos." summary="Da entrada às quatro saídas: análise, medição sem DOM, WASM e convergência"}

Para dominar qualquer ferramenta vale entender como ela pensa por dentro. Embora o Postext resolva decisões tipográficas complexas, sua arquitetura é surpreendentemente limpa: funciona como um **pipeline determinístico** sem efeitos colaterais, representado na :ref{id="pipeline-architecture"}. Se você entrega o mesmo Markdown, a mesma configuração e as mesmas fontes, ele produzirá sempre exatamente as mesmas páginas hoje, amanhã, no seu notebook ou em um servidor de produção, sem depender do sistema nem do navegador.

Essa natureza determinística muda por completo o modo de trabalhar. Não há um arquivo binário opaco sujeito a corrupção nem diferenças misteriosas entre o que você revisa na tela e o que envia à gráfica. Tudo nasce de uma única fonte da verdade e passa sempre pelas mesmas quatro etapas verificáveis: análise semântica, medição exata, composição e renderização.

## Separar o quê do como: conteúdo e configuração

O pipeline recebe três ingredientes independentes que nunca se misturam:

1. **Conteúdo em Markdown enriquecido.** Declara a estrutura e o significado: capítulos, subtítulos, parágrafos, listas, fórmulas, citações a figuras, notas de rodapé, entradas de índice, exercícios ou blocos de páginas compostas. Também inclui metadados YAML opcionais no primeiro capítulo (título, subtítulo e autor).
2. **Configuração de design (`config`).** Reúne as regras formais do livro: tamanho da página, margens espelhadas, famílias tipográficas, entrelinha, estilos de título e de boxe, paleta de cores, cabeços, modelos de páginas compostas e parâmetros de gráfica ou 3D.
3. **Recursos e fontes.** Imagens vetoriais ou fotográficas, modelos de tabela, vídeos e arquivos de tipografia (`.woff2`, `.ttf` ou `.otf`) que garantem a medição com métricas exatas em qualquer máquina.

Separar esses três planos significa que o mesmo manuscrito pode virar um romance de bolso em uma coluna, um manual acadêmico em coluna e meia ou uma revista em duas colunas trocando apenas a configuração, sem alterar uma única palavra do texto.

:::callout{type="concept" title="Uma regra irrenunciável do design"}
O texto lido pelo leitor vive sempre nos capítulos ou nos recursos (legendas de figura e rótulos SVG); a configuração guarda exclusivamente forma e regras. Graças a isso, corrigir um erro de digitação ou traduzir o livro para outro idioma nunca exige mexer no design.
:::

## Passo 1: Análise semântica do manuscrito

:index{term="analisador (AST)"}Ao receber um capítulo, o **analisador** percorre o Markdown enriquecido e constrói uma lista estruturada de blocos: títulos com seus atributos, parágrafos com trechos em negrito, itálico ou código, contêineres delimitados (`:::callout`, `:::exercise`, `::::page`), diretivas (`:::toc`, `:::index`), fórmulas matemáticas e notas de rodapé.

Ao mesmo tempo, valida a coerência inicial: verifica se as citações `:ref{id="…"}` apontam para recursos declarados, extrai as âncoras de referências cruzadas (`{#engine}`) e associa as definições de notas às suas chamadas. Os problemas detectados não interrompem a composição: ficam registrados para que o painel **Verificações** mostre a linha exata do arquivo onde corrigi-los.

## Passo 2: Medir texto sem tocar no DOM

:index{term="medição sem DOM"}Antes de decidir onde quebrar uma linha ou quantas cabem em uma coluna, o motor precisa saber a largura real de cada palavra. Em um navegador, a abordagem ingênua consiste em inserir o texto em um elemento oculto do DOM e ler seu tamanho. Esse método obriga o navegador a recalcular estilos e geometria (*reflow*) sem parar, travando a interface por centenas de milissegundos.

O Postext evita o DOM por completo, como ilustra a :ref{id="measurement-speed"}. Em vez disso, consulta as métricas dos glifos diretamente sobre um contexto de canvas leve — no navegador ou via biblioteca de canvas no Node e na CLI — e armazena em cache a largura de cada palavra, sílaba e espaço para cada combinação de fonte, peso e corpo.

Medir com aritmética pura sobre métricas em cache é entre **300 e 600 vezes mais rápido** do que consultar o DOM. Além disso, garante que as fontes estejam carregadas antes de começar: se uma família do Google Fonts ou um arquivo `.woff2` ainda estiver baixando, o motor aguarda ou refaz a medição assim que chega, evitando saltos enganosos de última hora.

## Passo 3: Quebra de linhas em WebAssembly

:index{term="WebAssembly (WASM)"}A operação mais intensa do motor é o **quebrador ótimo de linhas** (o algoritmo de Knuth–Plass que veremos em profundidade no capítulo 4). Embora exista uma implementação idêntica em TypeScript como alternativa imediata, o núcleo roda em um módulo **WebAssembly compilado a partir de Rust** de apenas trinta kilobytes.

O módulo WebAssembly é compilado em segundo plano sem bloquear a primeira pintura e acelera a quebra de parágrafos entre duas e três vezes, gerando exatamente as mesmas quebras de linha caractere por caractere. Cada linha produzida fica em cache indexada pelo texto, fonte, medida e ajustes tipográficos, de modo que editar um parágrafo só recalcula esse parágrafo e nunca o capítulo inteiro.

:::callout{type="figures" title="O motor em números" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× mais rápido**
Medir com métricas de canvas e aritmética evita *reflows* do DOM e permite compor capítulos inteiros entre duas teclas.

**7 passadas em loop**
Estrutura, medição, quebra de linhas, colunas, flutuantes, equilíbrio e ritmo vertical convergem em até 5 iterações.

**30 KB em WebAssembly**
O quebrador Knuth–Plass escrito em Rust executa em velocidade nativa e devolve resultados idênticos bit a bit em qualquer plataforma.

**4 saídas de 1 árvore**
Canvas, HTML, PDF/X e EPUB 3 leem exatamente as mesmas coordenadas da Árvore Virtual do Documento (VDT).

**Edição incremental**
Alterar um parágrafo só recompõe seu capítulo e atualiza os fólios seguintes sem reconstruir o livro inteiro.

**100% determinístico**
Sem estados ocultos nem dependência da largura da janela: as mesmas entradas produzem sempre páginas idênticas.
:::
:::

## Passo 4: Sete passadas e um loop de convergência

:index{term="loop de convergência"}Com as palavras medidas, a diagramação em si acontece em **sete passadas encadeadas**:

1. **Estruturação do conteúdo:** agrupa títulos, parágrafos, contêineres e referências na sequência lógica do capítulo.
2. **Medição e particionamento:** quebra cada parágrafo em linhas ótimas ajustadas à medida exata da coluna ou do quadro.
3. **Atribuição de colunas e páginas:** distribui os blocos em páginas e colunas respeitando margens, aberturas e quebras de paridade.
4. **Posicionamento de flutuantes:** coloca cada figura, tabela, vídeo ou boxe flutuante no primeiro espaço livre após sua citação.
5. **Resolução de restrições:** impede títulos isolados no pé, elimina linhas órfãs e viúvas e ancora as notas no rodapé da própria coluna.
6. **Equilíbrio de colunas:** nivela a altura das colunas enfrentadas com folgas controladas em espaços e títulos.
7. **Ritmo vertical:** devolve o bloco seguinte à grade de linhas de base compartilhada.

Essas passadas interagem entre si: resgatar um título órfão pode empurrar uma figura para a página seguinte, e essa figura pode alterar o equilíbrio de duas colunas. Por isso o Postext envolve as passadas no **loop de convergência** mostrado na :ref{id="convergence-loop"}: posiciona, verifica conflitos, aplica o ajuste de menor custo e repete até nada mudar — ou até o limite de cinco iterações, escolhendo sempre a solução de menor penalidade.

## O que acontece a cada tecla pressionada

:index{term="Web Worker"}Quando você digita no Sandbox, o motor não descarta o livro inteiro. Ele volta a analisar e medir apenas o parágrafo em edição, recompõe o capítulo atual dentro de um *Web Worker* para manter a interface fluida a 60 quadros por segundo e atualiza fólios, cabeços e índices dos capítulos seguintes somente quando muda o total de páginas do capítulo editado.

:index{term="edição incremental"}Se você pressionar outra tecla antes de o cálculo anterior terminar, o worker cancela a passada obsoleta de forma cooperativa e atende imediatamente o estado mais recente. Além disso, em capítulos longos o worker mantém fitas de medição por parágrafo (`tapesKey`) e reaproveita intactas as referências de objeto das páginas inalteradas, evitando repinturas desnecessárias. Assim, mesmo um manual ilustrado de dezenas de páginas responde com a leveza de um editor de texto simples e sem piscadas visuais ao atualizar cada página na tela.

## A Árvore Virtual do Documento (VDT)

:index{term="mapa de origem"}O resultado final do pipeline é a **Árvore Virtual do Documento** (:index{term="VDT (árvore virtual do documento)"}VDT): uma estrutura imutável de páginas, colunas, blocos, linhas, glifos medidos, figuras, tabelas, ornamentos e coordenadas reais expressas em milímetros e pontos. Cada linha guarda ainda um mapa de origem apontando para o caractere exato do Markdown de onde veio; graças a esse mapa, um clique em qualquer palavra da visualização leva o cursor do editor direto àquele ponto.

A VDT não sabe nada sobre HTML, Canvas nem PDF. Essa independência garante que todos os renderizadores — da visualização no navegador ao gerador de PDF/X para gráfica e ao livro 3D do Folio — desenhem exatamente o mesmo livro, sem desvios nem surpresas na exportação. Por ser um objeto plano e serializável, também pode ser inspecionada em testes unitários, guardada em cache ou comparada página a página entre commits do Git para detectar regressões visuais.

:::callout{type="syntax" title="Invocar o motor via código"}
Em qualquer aplicação JavaScript ou TypeScript bastam quatro linhas para compor um livro e gerar um PDF idêntico ao do Sandbox:

```js {title="compor.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Inspecionar e depurar a composição

:index{term="depuração (check --json)"}Um dos grandes benefícios de ter uma árvore virtual explícita é poder **inspecionar cada decisão tomada pelo motor**. Ao executar `postext check --json` ou abrir o painel **Verificações** do Sandbox, o Postext aponta com precisão de página e linha se uma figura se deslocou, se um bloco de código estourou a caixa, se falta um glifo ou se dois quadros se sobrepõem.

Além disso, a VDT preserva métricas de convergência (`converged: true`), custos tipográficos e intervalos de origem no Markdown, permitindo incluir testes automáticos de layout no seu repositório antes de publicar e bloquear qualquer compilação com estouros ou links quebrados.

:::callout{type="try"}
Abra o painel **Verificações** no Sandbox e experimente quebrar uma referência `:ref{id="…"}` neste capítulo: o motor localizará a falha na hora e levará você à linha exata em um clique.
:::

Essa transparência diferencia o Postext de uma caixa-preta: cada aviso traz seu número de página, sua categoria e seu deslocamento exato no Markdown, o que permite automatizar auditorias de diagramação em integração contínua do mesmo modo que se rodam testes unitários de código. Se uma edição de texto ou tradução empurra uma tabela para fora do lugar, deixa uma linha frouxa ou descompensa uma margem, o motor detecta o problema antes de chegar ao leitor ou à gráfica.

Com o pipeline claro — Markdown, configuração, medição sem DOM, quebra ótima e árvore virtual —, no próximo capítulo você vai aprender o vocabulário completo para redigir capítulos limpos, expressivos e reutilizáveis em qualquer formato.
