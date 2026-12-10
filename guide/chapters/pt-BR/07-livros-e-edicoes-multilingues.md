# Arquitetura do livro e edições multilíngues {#languages lead="Um livro é muito mais do que uma soma de capítulos: exige capa, sumário automático, partes com identidade cromática, cabeços vivos e a capacidade de viajar para outros idiomas e alfabetos sem duplicar o trabalho de design." summary="Anatomia do livro, estilos de capítulo, slots de design, partes e camadas por idioma"}

Até aqui cuidamos do grão fino da composição: linhas, parágrafos, colunas, figuras e notas. Mas um leitor não abre arquivos avulsos: ele segura um **livro** com ritmo, hierarquia e memória própria. No Postext, cada capítulo vive em seu próprio arquivo Markdown dentro da pasta do projeto, e o motor os encadeia em uma sequência contínua na qual fólios, cabeços, contadores de figuras e índice remissivo fluem do início ao fim.

A parte superior da :ref{id="book-anatomy-editions"} mostra as seis peças arquitetônicas que articulam uma obra completa: capa, sumário, folhas de rosto de parte, aberturas de capítulo, páginas duplas de texto corrido e índice remissivo. Todas nascem de regras reutilizáveis na configuração, nunca de páginas desenhadas à mão uma a uma em um programa de desktop.

## Estilos de título, estilos de capítulo e slots de design

:index{term="estilos de título"}Nem todas as seções de um livro devem se vestir da mesma forma. Uma capa não leva cabeço nem número de capítulo; um sumário costuma ser composto em uma coluna com colofão no pé; um apêndice técnico pode pedir corpo um pouco menor ou três colunas; e o índice remissivo volta a duas colunas sem numeração. Cada seção pede sua própria voz visual sem quebrar a unidade da obra.

O Postext resolve essa variedade por meio de dois mecanismos limpos:

1. **Estilos de título (`headingStyles`).** Ao adicionar `{style="contents"}` ou `{style="index"}` a um título `#`, você aplica um conjunto completo de regras para aquela seção: se leva número ou não, se entra no sumário, se abre em página par ou ímpar, se usa capitular (`dropCap: false`) e qual design de abertura ou cabeço adota.
2. :index{term="estilos de capítulo"}**Estilos de capítulo (`chapterStyles`).** Permitem mudar o formato geral de um capítulo inteiro — por exemplo, passar a uma coluna em um prefácio ou trocar de papel em um caderno de lâminas — herdando todo o resto do design principal do livro.

Capas, folhas de rosto de parte, aberturas e cabeços vivos são montados com **slots de design**: composições vetoriais declarativas de caixas, fios, imagens e textos preenchidos por marcadores dinâmicos (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` ou `{attr.lead}`). Cada peça se ancora na página, na sangria ou em outra caixa vizinha — como a faixa superior deste capítulo, que cresce sozinha se o título ocupa duas linhas. Nenhum texto editorial fica gravado à força na configuração: todos os marcadores leem sempre do Markdown, o que mantém o projeto limpo, auditável e fácil de traduzir para novos idiomas sem tocar nas coordenadas visuais.

:index{term="designs reutilizáveis"}:::callout{type="concept" title="Um design reutilizável para toda uma coleção" placement="top"}
Você pode salvar a configuração visual de um livro — paleta, tipografias, estilos de título, boxes e cabeços — como um **design** independente e testá-lo em um clique sobre qualquer outro manuscrito, ou aplicá-lo pela linha de comando com `--design` para unificar uma coleção editorial inteira.
:::

## Partes, paletas vivas e sumário automático

:index{term="partes e paletas"}Obras extensas dividem-se em blocos temáticos com o contêiner `:::part`, informando número, título e cor (por exemplo, `band=#8f6408` em `palette`). Esse breve bloco no início do primeiro capítulo de cada parte gera dois efeitos poderosos de uma vez:

- **Insere uma folha de rosto em página ímpar:** com a quebra configurada em `always-odd`, a página par anterior permanece limpa em branco para oferecer respiro visual e a abertura da parte surge à direita com o número romano, o título e a lista de capítulos daquela parte.
- **Recolore dinamicamente todo o livro daquele ponto em diante:** todos os elementos ligados ao token `band` — faixas de abertura, capitulares, subtítulos, fólios, marcadores e rótulos de figuras — assumem automaticamente a cor da parte (azul na Parte I, ouro na II, verde-azulado na III, vermelhão na IV e índigo na V) sem duplicar um único estilo.

:index{term="sumário (:::toc)"}O **sumário** é gerado onde você posiciona a diretiva `:::toc`. Exibe cada parte em sua própria cor, cada capítulo com seu número, título em Fraunces, subtítulo retirado do atributo `{summary="…"}`, pontos-guia e fólio exato. Além disso, `toc.groups.keepTogether: true` impede que o rótulo de uma parte fique isolado no pé da página sem seus capítulos.

## Um único livro, muitos idiomas e escritas

:index{term="edições multilíngues"}Traduzir um livro diagramado da maneira tradicional costuma ser um pesadelo: clona-se o arquivo de layout para cada idioma e, assim que alguém ajusta uma margem ou corrige uma tabela, é preciso repetir a mudança doze vezes à mão.

:index{term="configuração em camadas"}O Postext elimina esse problema com um **único arquivo `.postext` multilíngue** com configuração em camadas, como resume a parte inferior da :ref{id="book-anatomy-editions"} e detalha a :ref{id="edition-layers"}:

- **`config` (camada compartilhada):** guarda a geometria da página, a paleta, os estilos de boxe, os modelos e as regras comuns a todas as edições. Se você ajusta uma margem ou troca a cor da parte, a mudança alcança todos os idiomas de uma vez.
- **Camada leve por edição (`localized.<idioma>`):** guarda em `config` apenas os campos que mudam naquele idioma: código (`locale`), dicionário de hifenização, fontes específicas quando muda o alfabeto (grego, cirílico, árabe ou CJK), direção de escrita e traduções de legendas ou rótulos de figuras SVG.
- **`chapters.<idioma>`:** cada edição tem sua própria pasta de capítulos Markdown traduzidos. Imagens sem texto, âncoras de quadrinhos e áreas seguras são compartilhadas uma única vez.

## Traduzir vendo a página real ao vivo

Ao passar do inglês para o português ou o alemão, um texto costuma crescer entre 15% e 30%. Como cada edição do Postext recompõe colunas e flutuantes instantaneamente, quem traduz vê na hora se um título pulou para três linhas, se uma figura mudou de lugar ou se um cartão em uma página composta estourou.

O Sandbox facilita esse trabalho exibindo no painel **Design** um seletor para alternar entre *Todos os idiomas* (editar a base comum) e um idioma específico (aplicar um ajuste só para aquela edição), além de permitir criar uma nova edição linguística pelo menu do livro sem sair do navegador.

:::callout{type="try"}
No painel **Design › Cores**, clique em *Cor da parte* ou abra o menu **Designs** e experimente pré-visualizar temporariamente o design *Romance* ou *Revista* sobre este livro. Você verá toda a estética editorial mudar em um segundo sem alterar uma única palavra do texto; ao descartar o teste, o guia recupera seu visual original.
:::

## Organizar um livro em pastas e capítulos

No disco, um projeto Postext mantém uma estrutura limpa que favorece o trabalho em equipe com Git:

- **Capítulos ordenados por idioma:** cada capítulo vive em seu arquivo Markdown dentro da pasta do idioma (`chapters/pt-BR/`), listado em ordem no `preset.json`. Apenas o primeiro arquivo traz o bloco YAML inicial (`title`, `subtitle`, `author`) para alimentar os marcadores da capa e da sobrecapa gráfica.
- :index{term="unir livros (postext join)"}**Unir livros por partes (`postext join`):** quando vários autores ou tradutores trabalham em paralelo em capítulos diferentes, cada um pode entregar um pacote parcial com `{startAt=N}` no título de abertura; `postext join` integra os capítulos no lugar certo, renomeia recursos em conflito e preserva intacto o design comum do livro.
- :index{term="numeração romana (:::numbering)"}**Numeração flexível (`:::numbering`):** você pode abrir as páginas pré-textuais em algarismos romanos (`i, ii, iii`) e reiniciar a sequência arábica em `1` no início do primeiro capítulo, sem alterar o índice real de páginas do PDF nem quebrar os links do sumário.

## Projetar cabeços vivos, fólios e rodapés de abertura

:index{term="cabeços vivos e fólios"}Cabeços e rodapés não são textos fixos repetidos à mão, mas **slots de design**:index{term="slots de design"} filtrados por paridade (`parity: "even"` / `"odd"`) e por função de página (`pages: "body"`, `"opener"` ou `"blank"`):

- **Em páginas de miolo:** a página par (verso) exibe o título do livro à esquerda e a página ímpar (recto) alinha o capítulo atual (`{chapterTitle}`) à direita sobre um fio fino, enquanto o fólio aparece centralizado no pé na cor da parte.
- **Em aberturas de capítulo:** o cabeço superior é ocultado para deixar respirar a faixa de abertura e o fólio permanece centralizado no pé na mesma posição (`pages: "opener"`).
- **Em páginas em branco de cortesia:** tanto o cabeço quanto o fólio são suprimidos (`pages: "blank"`), deixando a página esquerda completamente limpa e silenciosa antes de cada abertura de parte ou capítulo.

## Fontes por escrita e alternativas abertas

:index{term="fontes de reserva"}Cada família tipográfica cobre um conjunto específico de glifos. Enquanto as edições latinas deste guia são compostas em Fraunces, Lora, Bricolage Grotesque e Geist, as edições grega e russa trocam automaticamente em sua camada `localized` para famílias com cobertura completa desses alfabetos, e as edições árabe, chinesa e japonesa selecionam fontes desenhadas para suas escritas. Ao trabalhar com uma fonte comercial de licença restrita, você pode declará-la com `redistributable: false` e associar uma fonte aberta de reserva (`fallback`) com largura equivalente para compartilhar pacotes sem violar licenças.

## Como adicionar um novo idioma a um livro existente

Quando sua primeira edição está pronta e você quer lançar uma tradução, o fluxo multilíngue do Postext se resume a quatro passos claros:

1. **Crie a nova edição no mesmo pacote:** no Sandbox escolha *Livros › Adicionar um idioma…* (ou crie a pasta `chapters/<idioma>/` no disco). Nunca clone o projeto nem duplique `config`.
2. **Traduza capítulos e legendas:** traduza os arquivos Markdown mantendo intactos os identificadores (`{#engine}`, `:ref{id="…"}` e `slot="…"`), e inclua em `localized.<idioma>.resources` apenas legendas, tabelas e textos alternativos traduzidos.
3. **Ajuste apenas o que muda naquela escrita:** se passar para outro alfabeto ou direção (como árabe ou japonês), adicione as famílias tipográficas e regras de pontuação em `localized.<idioma>.config`.
4. **Valide todas as edições juntas:** execute `postext check --locale <idioma>` para cada edição e confirme que nenhuma tradução gera avisos de glifos ausentes, estouros ou quebras indesejadas.

:::callout{type="concept" title="Uma mudança de design chega a doze idiomas no instante"}
Graças à configuração em camadas, corrigir uma margem ou alterar o tamanho dos subtítulos em `config` atualiza automaticamente todas as edições linguísticas do livro sem quebrar as particularidades de nenhum alfabeto.
:::

## Como declarar uma camada de idioma

Veja como é compacta a herança em camadas para que inglês e árabe convivam com português no mesmo arquivo `.postext`, declarando apenas os campos que realmente mudam em cada edição:

```json {title="camadas.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

Quando uma edição precisa apenas traduzir legendas, tabelas e textos alternativos, basta incluir o bloco `resources` dentro da sua entrada em `localized`: todo o restante — margens, grade de linhas de base, paleta e modelos — continua herdado automaticamente da base comum `config`.

## Testar designs alternativos sem risco

Em **Design › Designs** no Sandbox você pode pré-visualizar qualquer estilo salvo (*Romance*, *Manual*, *Revista*) ou aplicá-lo pelo terminal com `--design`; se não convencer, descarta o teste sem tocar no texto nem nas traduções. Esse fluxo torna seguro experimentar novas proporções de página, paletas editoriais ou hierarquias de títulos em projetos já avançados, comparando duas propostas visuais sobre o mesmo manuscrito real antes de fechar o projeto gráfico definitivo.

Esse mesmo princípio de separação rigorosa entre conteúdo e forma nos permite dar um salto na Parte III: ir além do texto corrido tradicional para construir páginas compostas por modelos, quadrinhos letreirados pelo motor, partituras musicais gravadas e cadernos de exercícios interativos prontos para o papel e a tela.
