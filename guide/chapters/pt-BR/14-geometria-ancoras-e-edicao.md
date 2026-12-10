# Geometria, âncoras, marcas e edição na página {#geometria-edicion lead="Traduzir um intervalo do Markdown em pixels exatos na página — e fazer o caminho inverso a partir de um clique ou tecla — permite grifar, comentar, preservar notas após revisões e escrever diretamente sobre um livro diagramado." summary="API de geometria, âncoras resistentes a revisões, sete marcas editoriais e edição direta"}

:index{term="integração!geometria e âncoras"}Uma das ideias mais poderosas do Postext é que o motor não esquece de onde veio cada letra. Cada linha do `VDTDocument` preserva seu vínculo exato com os índices UTF-16 do Markdown original. Graças a essa memória, quatro módulos independentes e componíveis — geometria, âncoras, marcas e edição — transformam páginas estáticas em superfícies plenamente interativas, tanto dentro do `postext-viewer` quanto sobre o seu próprio renderizador.

## Traduzir entre o Markdown e a página

As seis funções principais de geometria são exportadas de `postext` e `postext/geometry`. São operações somente leitura que nunca recompõem o documento e aplicam exatamente o mesmo cálculo posicional dos renderizadores de canvas, HTML e PDF. Por isso funcionam sem código especial em texto justificado, hifens de quebra, escrita bidirecional, páginas verticais, capitulares, quadros compostos girados e balões de quadrinhos, como ilustra a :ref{id="dev-geometry-anchors"}.

### De um intervalo às suas caixas: `rangeRects` e `caretRect`

A função `rangeRects()` retorna objetos `TextRect`, um para cada trecho contínuo de linha coberto pelo intervalo, ordenados por página e em ordem lógica de leitura. Se a seleção atravessar uma quebra de página ou misturar árabe e português na mesma linha, você receberá apenas os trechos visuais reais. Cada fragmento traz:

- **`rect`:** a caixa delimitadora alinhada aos eixos da página, suficiente para páginas horizontais sem rotação.
- **`quad`:** os quatro cantos exatos do polígono acompanhando o avanço da linha. Desenhar esse polígono garante fidelidade em escrita vertical, quadros girados e balões inclinados.
- **`baseline` e `fontSize`:** o segmento exato da linha de base (ideal para sublinhados) e o corpo em pixels daquele trecho.

Para desenhar um cursor entre dois caracteres, `caretRect()` devolve um segmento `CaretLine` (`from` e `to`) já orientado conforme o quadro ou a escrita. Em uma quebra automática de linha — ou em fronteira bidirecional —, o mesmo índice corresponde a dois pontos visuais: o fim de uma linha e o começo da seguinte. A propriedade `affinity` (`'upstream'` ou `'downstream'`) resolve essa ambiguidade indicando a qual lado o cursor se prende. Salvar esse campo junto ao índice evita que o cursor salte de linha ao repintar.

### De um ponto na página ao texto: `caretAt`, `wordAt` e `blockAt`

No sentido oposto, três consultas atendem a diferentes granularidades a partir de coordenadas `(x, y)` medidas em pixels da página:

- **`caretAt()`** encontra a fronteira entre caracteres mais próxima do clique, com `affinity` e `blockId`. Nas margens devolve `null`; se preferir obter sempre a parada de texto mais próxima mesmo com o clique fora da coluna, use `caretNear()`.
- **`wordAt()`** expande esse ponto para a palavra inteira via `Intl.Segmenter` no idioma do documento (incluindo chinês e japonês), mantendo o resultado no bloco e excluindo delimitadores Markdown colados como `**` ou `_`.
- **`blockAt()`** devolve o intervalo completo do parágrafo ou bloco atingido, mesmo que ele atravesse duas colunas ou páginas, o que é ideal para comentar blocos inteiros.

Essas consultas também contemplam sutilezas tipográficas: um clique na metade esquerda ou direita de uma capitular posiciona o cursor antes ou depois, a pontuação pendente CJK resolve-se atrás do sinal e em quadros sobrepostos prevalece o superior.

:::callout{type="syntax" title="Destacar a palavra clicada em um canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Paradas precisas e livros com vários capítulos

Todas as consultas compartilham um critério unificado sobre onde um cursor pode parar: respeita o *kerning* real letra a letra, cobre a altura completa junto a uma capitular, entra nos chips `:chip[…]`, percorre enunciados e alternativas de exercícios e gira dentro de títulos de faixa ou balões de quadrinhos. Por outro lado, células de tabela, glosas *ruby* e números automáticos de exercícios não aceitam cursor.

Quando uma página composta puxa conteúdo de outro capítulo, passe `ownChapter` e `chapter` nas opções para distinguir a qual arquivo Markdown pertence cada intervalo. Além disso, `postext/geometry` expõe primitivas de baixo nível como `moveCaret()` e `blockFrameMatrix()` caso prefira construir seu próprio cursor com setas adaptadas a escrita vertical ou da direita para a esquerda.

## Âncoras que sobrevivem às revisões

Um intervalo numérico `{ start, end }` só vale enquanto ninguém alterar uma vírgula acima daquele ponto. Assim que o autor acrescenta duas linhas no início do capítulo, todos os comentários posteriores ficam deslocados e apontam para palavras erradas.

O módulo `postext/annotate` resolve esse problema com funções puras que operam diretamente sobre strings — sem DOM, sem canvas e com resultados idênticos no navegador, no worker e no servidor. Em vez de salvar coordenadas cruas, guarde uma **âncora de texto** gerada com `textAnchor()`. Esse objeto JSON leve armazena o intervalo original, as palavras exatas e até 32 caracteres de contexto antes e depois (`before` e `after`), sempre aparados sem partir pares substitutos UTF-16. Também aceita intervalos vazios (`start === end`) para ancorar pontos de inserção ou marcadores de leitura.

Ao reabrir o capítulo após uma revisão externa, chame `resolveAnchor()`. A busca procede de modo determinístico do mais rigoroso ao mais flexível: primeiro testa a posição original; se falhou, busca o texto com todo o contexto; depois reduz progressivamente o contexto pela metade (16, 8 e 4 caracteres de cada lado) e, como última tentativa em intervalos com texto, busca o trecho sozinho. Nunca chuta diante de empate: se houver mais de uma ocorrência no nível ativo, para e entrega até 64 candidatos. A :ref{id="dev-anchor-states"} resume os quatro estados possíveis e como tratar cada um no seu fluxo de revisão.

### Aplicar alterações controladas: `applyEdits` e `mapOffset`

Quando é a própria aplicação quem altera o texto — por exemplo, ao aceitar sugestões de revisão —, não é necessário rebuscar as outras âncoras às cegas. A função `applyEdits()` aplica uma lista de edições não sobrepostas em uma única passada e devolve o novo Markdown, todas as âncoras já reposicionadas (com a flag `touched` se alguma edição mexeu no próprio texto delas) e um mapa `OffsetMap` serializável em JSON.

Com esse mapa, `mapOffset()` transfere qualquer outra posição externa — o cursor de um colaborador, uma seleção ativa ou o ponto de leitura — para a nova revisão escolhendo se um ponto de inserção fica `'before'` ou `'after'` do texto inserido.

No banco de dados, o padrão mais limpo consiste em manter uma tabela de revisões de capítulo (`markdown` intacto e `edit_map` opcional) e vincular cada comentário a um par capítulo-revisão junto com o JSON da âncora e seu estado (`placed`, `touched`, `ambiguous` ou `detached`), preservando rastreabilidade total de cada revisão e seus autores.

## Sete marcas editoriais prontas para pintar

Resolvidas as âncoras no Markdown atual, chega a hora de desenhá-las sobre as páginas. A função `layoutAnnotations()` converte uma lista de anotações em formas vetoriais prontas para pintar em canvas com `paintAnnotations()` ou sobrepor em SVG via `annotationsSvg()`, além de identificar qual marca está sob um clique com `annotationAt()`.

A :ref{id="dev-annotation-marks"} exibe o visual real dos sete tipos disponíveis e a :ref{id="dev-mark-kinds"} detalha seus campos. Todas as proporções escalam com o corpo tipográfico do texto marcado para harmonizar em qualquer tamanho de letra: o tachado cruza o centro óptico das minúsculas, o sublinhado respeita a linha de base (ou o lado direito na escrita vertical) e as cores padrão asseguram contraste mínimo de 3:1 tanto em papel branco quanto em fundo escuro.

Além disso, `layoutAnnotations()` resolve colisões automaticamente em cada página: desloca adiante pílulas de substituição ou inserção que coincidem na mesma linha e empilha com ordem as bandeiras de notas na margem (`noteSide: 'nearest'`, `'start'` ou `'end'`) para que nunca se sobreponham nem escapem da folha.

Em páginas RTL e verticais, as marcas seguem o mesmo fluxo sem ajustes extras: as bandeiras vão para a margem inicial ou final e as pílulas giram junto ao quadro. Você também pode ajustar `fontFamily`, `highlightOpacity` (0,35 por padrão), `paper` (para papel escuro) e `pages` para restringir folhas específicas. Recalcule `layoutAnnotations()` só quando mudar o documento ou as marcas, nunca a cada quadro.

Ao pintar no seu canvas, desenhe a página primeiro e as marcas por cima; como SVG sobre imagens, cada marca traz `<g data-annotation="id" data-kind="…">` e `annotationAt()` identifica as marcas sob qualquer clique.

:::callout{type="syntax" title="Calcular e pintar marcas em canvas ou SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'enviar' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Escrever diretamente sobre a página

:index{term="integração!edição na página"}Exibir páginas e anotá-las cobre leitura e revisão, mas muitos gestores editoriais querem ir um passo adiante: deixar o autor clicar em uma coluna diagramada e digitar diretamente sobre o livro como em um editor de texto, vendo linhas, colunas, notas e exercícios fluírem no instante sem jamais sair da visualização final.

O Postext oferece três níveis de entrada segundo o modo como sua aplicação armazena o documento:

1. **Editor pronto para uso:** use `createPageEditor()` ou `<PageEditor>` se você guarda Markdown. Uma chamada coordena visualizador editável, worker, histórico e previsão antecipada.
2. **Loop próprio sobre Markdown:** ative `editable: true` com `applyEdit()` se você gerencia seu próprio worker ou histórico.
3. **Modelo próprio:** com uma árvore de nós ou documento colaborativo, o visualizador emite eventos `edit` sobre o Markdown para traduzi-los em suas operações internas.

### A diagramação de edição (`editing: true`)

Compor para gráfica e compor enquanto alguém digita pedem regras distintas para espaços invisíveis. Na impressão, o Postext limpa espaços extras no fim de linha e descarta parágrafos vazios; ao digitar, por outro lado, pressionar espaço ou Enter deve mover o cursor e abrir um lugar visível onde continuar escrevendo.

Ativar `editing: true` em `PostextContent` resolve essa tensão sem alterar o design: preserva espaços internos e iniciais, deixa pendurar espaços finais (`hangingSpaces`) sem deformar linhas justificadas e cria paradas de cursor em parágrafos e trechos vazios de exercícios. Ao exportar PDF ou EPUB, compile sem `editing: true` para limpá-los.

### O editor de páginas e a diagramação antecipada

O módulo `postext-viewer/editor` integra todas essas peças em uma experiência de escrita fluida (:ref{id="dev-editing-loop"}). Após cada tecla, `applyEdit()` atualiza o Markdown escapando sintaxe conflitante (`syntax: 'text'`) e `createHistory()` agrupa rajadas em passos de desfazer.

Para pintar cada letra antes do próximo quadro de 60 Hz sem aguardar o Web Worker, o editor ativa `ahead: true` (`createLayoutAhead`): recalcula localmente o parágrafo ativo em **8,3 ms de mediana** (194 de 200 teclas), enquanto o worker recompõe o capítulo completo em segundo plano e `setDocument()` troca páginas sem piscadas.

### Controle pela interface e salvamento seguro

Conectar a barra de ferramentas é direto: `apply()` executa qualquer `inputType` (como negrito, itálico ou inserção de link), `undo()` e `redo()` controlam o histórico e `onEdit` com `preventDefault()` protege trechos bloqueados ou aprovados. Para mudanças externas use `setMarkdown()`, `setConfig()` e `settled()`, persista o texto no evento `change` e atualize o DOM auxiliar apenas em `layout`. No React, `<PageEditor>` vem de `postext-viewer/editor/react` (sem carregar o worker se você usa só o visualizador), e com modelo próprio `editable: true` entrega cada tecla, colagem e IME como evento `edit` pronto para sincronizar com seu estado colaborativo ou árvore de documentos.

:::callout{type="syntax" title="Montar o editor completo em uma chamada" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### O que convém lembrar antes de ativar edição direta

Antes de liberar a escrita sobre a página na sua aplicação, confira quatro cuidados simples:

- **Separe edição e impressão:** ative `editing: true` só enquanto o autor escreve, para preservar espaços pendentes e parágrafos vazios; ao exportar PDF, EPUB ou provas finais, compile sem essa flag.
- **Não bloqueie o quadro de digitação:** salve o Markdown no evento síncrono `change` (com *debounce* para o servidor), mas atualize contadores de página ou painéis DOM somente no evento `layout`.
- **Reaproveite o worker entre capítulos:** passe sua instância de `createLayoutWorker()` na opção `worker` para não recarregar fontes nem descartar caches ao trocar de capítulo, e lembre-se de chamar `destroy()` ao desmontar a tela para liberar toda a memória alocada.
- **Meça em capítulos reais:** teste rajadas de digitação, colagens longas, Enter e Backspace nos seus próprios capítulos extensos para confirmar que a latência permanece abaixo de um quadro de 60 Hz mesmo em notebooks modestos.

### Escolhendo o nível certo para o seu produto

Se a sua equipe já armazena os capítulos como texto Markdown, começar por `createPageEditor()` ou `<PageEditor>` elimina quase todo o código de cola entre teclado, IME, histórico e worker. Quando o produto exige edição colaborativa em tempo real ou uma árvore de documentos própria, descer para `editable: true` com `applyEdit()` entrega controle total sem abrir mão da fidelidade tipográfica da página composta.

Com geometria, âncoras, marcas e edição interativa resolvidas no navegador, o último capítulo leva o mesmo motor ao servidor e revisa os requisitos de memória, desempenho e segurança em produção. Se preferir não manter composição própria no cliente, lá você também verá como automatizar provas anotadas, exportações e validações contínuas via Node ou linha de comando.
