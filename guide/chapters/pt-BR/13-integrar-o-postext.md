:::part{number="V" title="Integração e desenvolvimento" palette="band=#4a3b7c"}
13. Integrar o Postext na sua aplicação
14. Geometria, âncoras, marcas e edição na página
15. Servidores, pipelines e ida a produção
:::

# Integrar o Postext na sua aplicação {#integracion lead="O Postext não é apenas um editor visual nem uma ferramenta de terminal: é um núcleo modular em TypeScript criado para incorporar páginas reais de livro em gestores editoriais, apps de leitura, plataformas educacionais e fluxos de publicação." summary="Modelo Markdown e UTF-16, pacotes e entradas, carga de livros, Web Workers e postext-viewer"}

:index{term="integração!arquitetura e visualizador"}Até aqui usamos o Postext como autores, designers ou técnicos de pré-impressão. Contudo, muitas equipes constroem produtos próprios sobre o motor: um gestor de conteúdo em que autores e revisores comentam provas ao vivo, uma biblioteca digital onde cada leitor grifa trechos e mantém suas notas sincronizadas entre edições, ou uma plataforma de ensino que compõe livros interativos direto do banco de dados corporativo.

Esta quinta parte foi escrita para quem desenvolve esses sistemas. Nos próximos três capítulos veremos como os pacotes oficiais se encaixam, como carregar livros e fontes sem travar a interface, como traduzir qualquer clique em posições exatas do texto e como ir a produção com garantias sólidas de desempenho, memória e segurança desde o primeiro dia do seu produto, sem surpresas ao escalar.

## Duas famílias de produto e uma fronteira clara

Embora existam aplicações muito diversas construídas sobre o Postext, a maioria se encaixa em um de dois cenários:

- **Sistemas editoriais e de revisão.** Um CMS ou plataforma de copidesque onde vários perfis redigem, comentam e aprovam livros. A equipe precisa pré-visualizar páginas reais, selecionar uma frase para deixar uma observação ou sugerir uma troca nas entrelinhas e reencontrar esse comentário após reescrever o capítulo.
- **Aplicações de leitura e estudo.** Um leitor digital, portal educativo ou biblioteca que exibe obras já fechadas. Seus leitores alternam entre uma e duas páginas, grifam passagens em cores, mantêm um caderno lateral de notas e retomam a leitura de onde pararam.

Ambos os perfis compartilham exatamente os mesmos pacotes porque a API mantém uma fronteira de responsabilidade deliberadamente nítida, resumida na :ref{id="dev-integration-arch"}. **O Postext cuida da composição tipográfica, da geometria e do traçado; seu sistema preserva controle absoluto da regra de negócio.**

Você não encontrará usuários, permissões, estados de aprovação nem fios de comentários em nenhum pacote oficial. Sua aplicação guarda esses registros no próprio banco de dados e os traduz em quatro primitivos que o motor entende: um **intervalo** do Markdown, uma **âncora** com contexto, uma **anotação** visual e uma **edição** de texto.

:::callout{type="concept" title="Duas regras de ouro do modelo de integração"}
**1. O Markdown é sua fonte da verdade.** Cada capítulo vive no seu armazenamento junto à configuração, fontes e recursos. Toda resposta do motor remete sempre a esse texto original.

**2. Os intervalos são índices UTF-16 por capítulo.** Um intervalo tem a forma `{ start, end }` com `end` exclusivo, contado do zero e incluindo o *frontmatter*. Assim, `markdown.slice(start, end)` devolve as palavras exatas. Salve sempre o identificador do capítulo junto a cada intervalo.
:::

## Pacotes, pontos de entrada e instalação

O núcleo (`postext`) e o visualizador (`postext-viewer`) são publicados de forma sincronizada no npm e no JSR (`@postext/postext` e `@postext/viewer`). Como o visualizador declara `postext` como dependência entre pares (*peer dependency*), instale os dois juntos para garantir que sua aplicação compartilhe **uma única instância** do motor em memória.

Esse detalhe é crucial: `postext` mantém um registro de imagens decodificadas, fontes e caches por instância do módulo. Se o gerenciador de pacotes duplicar o motor em dois caminhos diferentes, o visualizador não enxergará as imagens registradas pelo seu código. Com npm ou Bun use os pacotes do npm; Deno e pnpm resolvem uma única cópia via JSR, e no *esm.sh* adicione `?deps=postext@<versão>` à importação do visualizador.

Cada pacote expõe vários pontos de entrada para carregar apenas o necessário, resumidos na :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Início mínimo com fontes e visualizador"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Carregar livros, fontes e imagens

:index{term="VDT (árvore virtual do documento)"}Todas as consultas de geometria, marcas e renderização partem do objeto `VDTDocument` devolvido por `buildDocument()`. É uma função síncrona e tolerante a falhas: diante de uma referência quebrada ou fonte ausente aplica um recurso alternativo e registra o aviso em `doc.contentWarnings` com tipo, página e posições no Markdown.

Ao trabalhar com pacotes `.postext`, o módulo `postext/bundle` simplifica todo o ciclo. `openBundle()` abre o ZIP, aplica `migrateConfig()` se vier de versão anterior e entrega capítulos, configuração, recursos, arquivos e idioma. Depois, `loadBundleFonts()` e `registerBundleImages()` preparam fontes e imagens, e `buildBundle()` diagrama todos os capítulos em sequência. No sentido inverso, `createBundle()` empacota seus registros em um `.postext`.

### Fontes prontas antes de medir e imagens

Ao diagramar, o Postext mede cada palavra com as variantes tipográficas carregadas naquele instante; se uma fonte ainda estiver baixando, ele medirá com uma substituta do sistema e produzirá quebras de linha erradas. Use `prepareFonts()` com uma função `resolve` — que baixa apenas famílias, pesos e blocos `unicode-range` usados — ou `buildDocumentWithFonts()`, que prepara as fontes e refaz a composição se detectar variante faltante. Além disso, `onFontsChanged()` avisa quando uma variante chega depois.

Para imagens, bastam suas dimensões declaradas na composição, mas ao pintar em canvas é preciso registrar cada arquivo via `registerResourceImage()` ou `registerSvgImage()`. Se uma imagem terminar de carregar após a primeira pintura, basta chamar `viewer.repaint()`.

### Encadear capítulos e diagramar em Web Worker

:index{term="Web Worker"}Em um livro extenso, evite recompor todos os capítulos a cada alteração: diagrama apenas o capítulo ativo passando o estado `continuation` (páginas anteriores, paridade e contadores) e o `outline` do livro (títulos e índices). Assim ele preserva fólios e referências sem pagar o custo da obra inteira.

Para que a interface nunca sofra travamentos com capítulos longos, o módulo `postext/worker` oferece `createLayoutWorker()`, que compõe fora da thread principal com duas otimizações pensadas para livros extensos:

- **Cache por `cacheKey`:** guarda os oito últimos capítulos diagramados para reabrir seções no instante.
- **Fitas por `tapesKey`:** grava medições por parágrafo e devolve as mesmas referências de objeto para páginas intactas, acelerando repinturas do visualizador.

Lembre-se de que um Web Worker não enxerga as fontes carregadas na página principal: transfira as variantes com `prepareFonts()` ou `registerFonts()` do próprio worker. Imagens só entram na pintura e nunca precisam ser enviadas ao worker.

:::callout{type="note" title="Não normalize o Markdown em tempo real"}
Todos os índices contam unidades UTF-16 sobre a string exata entregue ao motor, incluindo retornos `\r` e caracteres fora do plano básico (duas posições). Se o backend alterar quebras de linha ou aplicar normalização Unicode ao salvar, deslocará as âncoras: normalize uma única vez na importação.
:::

## O visualizador de páginas (`postext-viewer`)

O pacote `postext-viewer` monta uma visão rolável e acessível em qualquer contêiner HTML com altura explícita (como `height: 80vh`, ou `flex: 1; min-height: 0` em Flex ou Grid). Para que um livro de seiscentas páginas consuma a mesma memória que um capítulo curto, ele mantém pintadas apenas as páginas visíveis mais uma margem `overscan` acima e abaixo (duas por padrão), liberando os canvas ao sair dessa janela.

As opções comuns mudam em tempo real com `setOptions()` sem reiniciar o visualizador: `zoom` (`'fit-width'`, `'fit-page'` ou numérico), `trim: true` (oculta sangrias e marcas preservando coordenadas), `spread: 'facing'` (páginas duplas conforme a encadernação) e `labels` (rótulos acessíveis no seu idioma).

Ao receber uma nova composição, `setDocument()` compara o documento página a página: folhas intactas não piscam nem desmontam camadas, enquanto as modificadas são pintadas em canvas auxiliar e trocadas sem mover a rolagem.

### Eventos, camadas personalizadas e frameworks

Inscrevendo-se com `viewer.on()` você recebe cada interação traduzida em intervalos do Markdown. Diferencie os dois eventos de seleção: `selectionchange` dispara enquanto o usuário arrasta (ideal para habilitar botões) e `select` uma única vez ao soltar o ponteiro ou dar clique duplo (ideal para abrir menu ou formulário). Com `controlledSelection: true` ou `preventDefault()` em `selectionrequest` você filtra qualquer seleção. Outros eventos essenciais são `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` e `documentchange`.

Com `addLayer()` você sobrepõe a cada página traçados próprios em canvas (`paint`) ou nós DOM (`mount` e `update`) que nascem e desmontam no ritmo da janela pintada. Para React, `postext-viewer/react` oferece `<PostextViewer>`, sincronizando props e eventos sem recriar a instância; em Vue, Svelte ou Angular basta montar no nó DOM e chamar `destroy()` ao desmontar.

## Aplicações de leitura e estudo

Quem constrói um leitor digital ou plataforma de estudo combina essas peças em três padrões diretos:

1. **Ajuste a palavras completas.** Ao receber `select`, amplie o intervalo com `wordRangeAt()` — compatível com chinês e japonês — e ignore eventos com `source === 'api'` para evitar rebotes ao atualizar a seleção.
2. **Barra flutuante e caderno.** Use `rangeRects()` com `pageToClient()` para posicionar uma barra de cores sobre o trecho, ajustando-a em `scroll` e `zoomchange`. No painel lateral, `revealAnnotation()` centraliza cada nota e `pageLabel` entrega o fólio real (incluindo algarismos romanos).
3. **Ponto de leitura estável.** Em edição fixa basta guardar `scrollPosition` (`pageIndex` e `fraction`). Se precisar sobreviver a edições revisadas, combine `caretNear()` com uma âncora vazia e recupere o ponto com `revealOffset()`.

Se o seu produto já renderiza páginas próprias, o capítulo seguinte detalha geometria, âncoras, marcas e edição direta.
