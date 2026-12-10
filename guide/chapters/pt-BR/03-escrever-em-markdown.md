# Escrever em Markdown editorial {#markdown lead="Todo este livro está escrito em texto puro com um punhado de extensões limpas e legíveis. Edita-se com conforto em qualquer editor, vive no Git sem atritos e expressa o que é cada peça do texto, nunca em qual milímetro ela cai." summary="Sintaxe básica, extensões editoriais, referências, boxes, código e boas práticas"}

Antes de explorar os bastidores tipográficos do motor, convém dominar a linguagem com que você conversa com ele: o **Markdown enriquecido do Postext**:index{term="Markdown enriquecido"}. Se você já escreveu um arquivo `README` ou anotações em Markdown, conhece mais da metade do caminho. As extensões acrescentadas pelo Postext seguem sempre a mesma filosofia: incorporar o que todo livro real precisa — figuras numeradas, notas de rodapé, boxes, índices, fórmulas ou exercícios — mantendo o texto perfeitamente legível mesmo sem visualização prévia.

A :ref{id="markdown-to-page"} mostra de relance essa tradução direta: cada marca simples escrita no arquivo `.md` aciona uma regra concreta da configuração e se transforma automaticamente em um elemento diagramado na página.

## A base: Markdown claro e limpo

Para o corpo habitual de um livro basta o repertório clássico:

- **Títulos de seis níveis** (`#` a `######`): reservam o nível `#` para o título de cada capítulo e `##`, `###` para suas seções. A hierarquia real do texto alimenta automaticamente o sumário e os cabeços vivos.
- **Ênfase em linha:** negrito com `**duplo asterisco**`, itálico com `_sublinhado_` ou `*asterisco*`, ênfase combinada com `***triplo asterisco***`, código em linha entre crases, sobrescrito com `^texto^`, subscrito com `~texto~` e tachado com `~~texto~~`. Se precisar imprimir literalmente algum desses símbolos (como `\$25`), anteponha uma barra invertida (`\*`).
- **Listas e citações:** listas com marcadores (`-`) ou numeradas (`1.`) aninhadas em até cinco níveis usando dois espaços por nível, e citações em bloco com `>`. Um detalhe importante: as listas preservam o número inicial e cada item é escrito em uma única linha.
- **Linhas em branco entre blocos:** separe sempre com uma linha em branco os parágrafos das listas, dos blocos delimitados, das citações e das diretivas. Assim o analisador distingue sem ambiguidade onde termina cada bloco.

:::callout{type="concept" title="O que NÃO é Markdown do Postext"}
Diferentemente de CommonMark ou GitHub Flavored Markdown, o Postext **não usa tabelas com barras verticais (`|`), nem HTML embutido, nem imagens em linha `![](...)`, nem linhas `---`**. Tabelas e figuras são *recursos* reutilizáveis com legenda, numeração e posicionamento próprios, citados com `:ref` ou inseridos com `::resource` para compartilhá-los entre edições sem tocar no texto nem duplicar imagens.
:::

## Extensões editoriais: a caixa de ferramentas completa

Um livro precisa expressar muito mais do que parágrafos e marcadores. A :ref{id="document-format"} reúne todas as extensões disponíveis em uma única tabela de referência, organizadas em quatro famílias fáceis de lembrar:

1. :index{term="referências cruzadas"}**Atributos em títulos (`{…}`).** No fim de qualquer título você pode incluir um identificador para referências cruzadas (`{#engine}`), um estilo de abertura (`{style="cover"}`), um texto de abertura (`{lead="…"}`), um resumo para o sumário (`{summary="…"}`) ou indicar `{toc="false"}` se não deve constar no sumário.
2. :index{term="quebras de página (:::pagebreak)"}:index{term="espaço vertical (:::space)"}:index{term="diretivas de bloco"}**Diretivas de bloco (`:::nome`).** Uma linha independente que executa uma ação estrutural naquele ponto: `:::toc` gera o sumário, `:::index` compõe o índice remissivo, `:::pagebreak` insere quebra de página com paridade opcional, `:::columnbreak` muda de coluna e `:::space{lines=2}` abre espaço vertical exato em linhas de grade — nunca empilhe linhas em branco extras para criar respiro.
3. :index{term="contêineres delimitados"}**Contêineres delimitados (`:::bloco` … `:::`).** Envolvem vários parágrafos com um papel editorial próprio: `:::callout` abre boxes, `:::part` inicia uma abertura de parte e muda sua cor, `:::paragraphs` altera o estilo de um grupo de parágrafos, `:::columns` equilibra várias colunas, `:::verse` preserva cada verso, `:::exercise` cria atividades e `::::page` define uma página composta.
4. :index{term="versaletes (:smallcaps)"}**Marcas na linha (`:marca[…]`).** Enriquecem palavras específicas sem quebrar o fluxo: `:chip[Esc]` desenha uma tecla, `:chip[ativo]{style="state"}` mostra um estado, `:mark[ideia essencial]` destaca texto com faixa de cor, `:swatch` insere uma amostra cromática :swatch{color="#2b4acb"} em linha, `:smallcaps[Século XXI]` aplica versaletes autênticos e `:tab` alinha colunas com tabuladores. Todas essas marcas herdam tipografia, espaçamento e contraste da configuração central; basta ajustar um tom na paleta do livro para atualizar dezenas de ocorrências no manuscrito inteiro de uma só vez.

## Citar figuras, tabelas, capítulos e bibliografia

Uma das ideias mais poderosas do Postext é que **você nunca posiciona uma figura à mão no meio de uma frase**. Imagens, diagramas SVG, tabelas e vídeos são declarados como *recursos* com um identificador único, e no Markdown basta mencioná-los com `:ref{id="…"}`.

Na primeira vez em que `:ref{id="markdown-to-page"}` aparece no capítulo, o motor faz duas coisas ao mesmo tempo: imprime seu rótulo numerado (*Figura 3.1*) na cor da parte e agenda o recurso para flutuar até o primeiro espaço livre depois daquela frase. Se voltar a mencioná-lo dois parágrafos adiante, imprime apenas o rótulo sem duplicar a imagem. Quando um recurso precisa ficar em um ponto fixo (um ornamento ou pequena tabela sem número), use `::resource{id="…"}` em sua própria linha.

:index{term="bibliografia (CSL)"}A mesma marca `:ref` serve para **referências cruzadas** a qualquer capítulo ou seção que leve um identificador como `{#engine}`: `:ref{id="engine"}` imprime número e título, e com `style="page"` imprime o número de página sempre atualizado (*veja a página 10*). Para trabalhos acadêmicos, o Postext aceita ainda citações bibliográficas no estilo Pandoc (`[@knuth1984]`), formatadas com CSL segundo normas como APA ou Chicago e reunidas ao final por meio de `:::bibliography`.

## Notas de rodapé, links no papel, matemática e código

- **Notas de rodapé:** escreva `[^id]` junto à palavra anotada e defina o texto mais abaixo no capítulo com `[^id]: Texto da nota.` O motor numera as notas na ordem de leitura, traça o fio separador e as ancora no pé da mesma coluna em que aparecem.
- :index{term="links com QR no papel"}**Links pensados para papel e tela:** escreva sempre links padrão `[texto](https://…)`. Em HTML e EPUB funcionam como hiperlinks normais; no papel e no PDF, a configuração `links.print` pode convertê-los automaticamente em notas de rodapé com a URL abreviada e um código QR escaneável, sem poluir o texto com endereços longos.
- **Matemática em sintaxe LaTeX:** fórmulas em linha ficam entre cifrões (`$a^2 + b^2 = c^2$`) e equações centralizadas entre cifrões duplos (`$$…$$`), desenhadas como vetores nítidos em todas as saídas.
- :index{term="código realçado"}**Blocos de código:** use três crases com a linguagem e atributos opcionais de título, numeração de linhas e realce. Nada dentro do bloco é interpretado como Markdown, dispensando escapes; além disso, o realce léxico integrado cobre mais de trinta linguagens com contraste WCAG verificado no papel e na tela:

```js {title="livro.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'pt-BR',
});
console.log(vdt.pages.length);
```

As cores de sintaxe, o fundo do bloco e os números de linha são configurados uma única vez em `codeStyle`, de modo que todas as listagens do livro compartilham o mesmo contraste acessível.

## Cinco hábitos para escrever a favor do motor

Escrever para um motor editorial pede abandonar alguns costumes herdados dos editores de texto:

1. **Não insira quebras de linha manuais nem espaços múltiplos** para "ajeitar" como uma frase cai; deixe o quebrador de parágrafos e os tabuladores fazerem o trabalho.
2. **Respeite a ordem dos níveis de título** (`#`, depois `##`, depois `###`): não salte de `#` para `####` só porque prefere um corpo menor.
3. **Use `:::space` em vez de empilhar linhas em branco** quando quiser uma pausa visual deliberada entre cenas ou antes de uma assinatura.
4. **Descreva cada imagem com texto alternativo (`altText`)**: eleva a acessibilidade do PDF/UA e do EPUB sem esforço extra.
5. **Confie no painel Verificações:** se esquecer de fechar um boxe, digitar um `:ref` inexistente ou deixar uma nota órfã, o motor apontará a linha exata antes de publicar.

:::callout{type="try" placement="top"}
No painel **Texto**, adicione um bloco `:::callout{type="concept"}` com uma frase sua ao final desta seção, seguido de `:::` em linha própria. Você verá surgir o cartão com fundo suave e título na cor da parte no mesmo instante.
:::

## Exemplo completo: um capítulo real de ponta a ponta

Para fixar tudo o que vimos, observe como os blocos mais comuns se combinam em um capítulo breve e perfeitamente válido. Note que há sempre uma linha em branco ao redor de cada bloco e nenhuma coordenada visual escrita à mão:

```markdown {title="01-luz.md"}
# A luz e a cor {
  lead="Como o olho percebe o espectro."
}

O experimento da :ref{id="prisma"} mostrou
que a luz branca reúne várias cores[^1].

:::callout{type="concept"}
O comprimento de onda se mede com $\lambda$.
:::

[^1]: Newton publicou seus ensaios em 1704.
```

## Erros comuns ao começar (e como evitá-los)

Para quem vem de editores tradicionais de Markdown, há tropeços recorrentes fáceis de evitar desde o primeiro dia:

- **Colar uma lista ou um bloco sob um parágrafo sem linha em branco:** o analisador o absorverá dentro do parágrafo anterior. Deixe sempre uma linha vazia antes e depois de cada lista, boxe ou fórmula `$$`.
- **Iniciar parágrafos com um ano seguido de ponto** (como `1978. Knuth publicou…`): o Markdown interpreta isso como lista numerada. Reescreva a frase ou anteponha o caractere invisível `U+2060`.
- **Usar hífen no lugar de travessão em diálogos:** um hífen curto seguido de espaço (`- Olá`) cria uma lista com marcador; em narrativa em português use sempre o travessão tipográfico (`— Olá`).
- **Escrever tabelas com barras verticais (`|`):** no Postext as tabelas são recursos estruturados em JSON ou editáveis no painel **Recursos**, permitindo mesclagens, estilos globais e divisão automática entre páginas.
- **Misturar vários capítulos em um único arquivo gigante:** dividir o livro em um arquivo Markdown por capítulo acelera a composição incremental, facilita revisões no Git e permite abrir cada capítulo com estilo ou paridade próprios.

:::callout{type="concept" title="Um só texto para todas as saídas"}
Mantendo seu Markdown livre de truques visuais — sem quebras de linha forçadas nem espaços manuais —, o mesmo arquivo produzirá sem retoques um livro impresso impecável, uma página web legível no celular e um EPUB fluido acessível.
:::

Com a linguagem de escrita dominada, na Parte II passamos ao ofício tipográfico clássico: como o motor esculpe cada linha, equilibra colunas enfrentadas e coordena livros multilíngues complexos.
