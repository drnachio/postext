# Pré-impressão, acabamentos e o livro em 3D {#press lead="Uma gráfica faz perguntas bem diferentes das de uma tela: se as imagens têm resolução bastante, se o preto do texto imprime em uma só chapa, se há tintas metálicas ou facas de corte e quanto mede a lombada real. O Postext resolve tudo e deixa você segurar o livro em 3D antes de imprimir uma folha." summary="Verificações, contraste, cor CMYK/ICC, tintas especiais, facas, capa, PDF/X e Folio 3D"}

:index{term="tintas especiais (PANTONE)"}Entre um arquivo bonito no monitor e um caderno pronto para entrar em máquina há detalhes técnicos decisivos. Um texto preto composto em quatro tintas (CMYK) produz halos borrados no menor desvio de registro; uma fotografia a 90 pontos por polegada parece aceitável na tela, mas empasta no papel couché; uma faixa sem sangria deixa um filete branco incômodo quando a guilhotina refila o livro. O Postext incorpora todas as checagens e recursos de **pré-impressão profissional** diretamente no motor e no Sandbox.

Neste capítulo percorremos essa reta final rumo à gráfica: das auditorias automáticas de integridade e contraste à conversão de cor com perfis ICC, tintas especiais metálicas, facas de corte, cálculo automático de lombada e inspeção física do exemplar no Folio 3D.

## Verificação contínua, contraste e preflight

:index{term="Verificações e preflight"}Enquanto você edita, o painel **Verificações** (e o comando `postext check` no terminal) analisa o livro inteiro em segundo plano e agrupa três famílias de checagens:

- **Integridade e diagramação:** detecta referências `:ref` quebradas, fontes sem algum caractere do texto, estouros em quadros de páginas compostas, saltos de nível em títulos, linhas frouxas demais e texto editorial inserido por engano na configuração.
- :index{term="contraste WCAG"}**Acessibilidade e contraste WCAG:** calcula a taxa de contraste de cada par de texto e fundo — no corpo, subtítulos, boxes, tabelas e código —, distingue o mínimo AA do nível AAA para texto pequeno e avisa quando um traço fino sobre fundo colorido prejudica a leitura.
- **Preflight gráfico:** antes de exportar o PDF final, verifica se todas as fotos atingem a resolução mínima no tamanho impresso (300 dpi por padrão; aviso abaixo de 150 dpi), se nenhuma imagem ficou em RGB sem conversão quando o destino é CMYK, se áreas sangradas avançam ao menos 3 milímetros além do corte e se não há fios capilares finos demais para a chapa.

## Cor CMYK, tintas especiais e acabamentos

:index{term="preto puro (K100)"}:index{term="PDF!PDF/X-1a e PDF/X-4"}:index{term="cor CMYK e perfis ICC"}As cores desenhadas na tela são descritas em RGB, mas uma gráfica offset ou digital trabalha com tintas físicas. O Postext converte o livro usando perfis **ICC reais** (como *FOGRA39* na Europa ou *SWOP* na América do Norte), gerencia **preto puro (`K = 100%`)** com sobreimpressão controlada no texto corrido para evitar halos e gera PDFs compatíveis com os padrões **PDF/X-1a** e **PDF/X-4** prontos para envio direto à gráfica.

Além da quadricromia, a paleta aceita **tintas especiais** (*spot inks*, como catálogos Pantone) e **acabamentos especiais**:

- **Tintas metálicas e hot stamping (*foil*):** neste próprio guia, a cor ouro (`#d8a21b`) é declarada como `PANTONE 871 C` com acabamento metálico. Na tela aparece como um amarelo ocre limpo; no PDF/X segue em chapa própria `Separation`, e no Folio 3D brilha como ouro real ao girar o livro sob a luz.
- :index{term="verniz localizado"}**Verniz localizado (brilho, acetinado ou fosco), tinta branca em papéis escuros e tintas fluorescentes:** declaram-se na paleta ou na capa e são inspecionados chapa por chapa na prévia de separações do Sandbox, incluindo a impressão econômica em **duas tintas** (preto mais uma única cor corporativa).

## Facas de corte e folha completa da capa

Alguns livros — livros infantis, catálogos de arquitetura, edições de design — perfuram fisicamente o papel com uma **faca de corte**:index{term="facas de corte"}. No Postext as formas de corte vivem em `dieCuts.shapes` e o capítulo apenas as cita com `:::diecut{die="janela"}`. Como mostra a :ref{id="die-cut"}, o motor faz o texto contornar automaticamente a abertura, espelha o recorte no verso da folha, inclui a chapa técnica `CutContour` no PDF gráfico e mostra no Folio 3D o vazado atravessando quantas folhas corresponderem.

:index{term="capa e lombada automática"}Para a encadernação, o sistema de **capa gráfica** (`production` + `cover` + `cover.md`) compõe a folha plana completa mostrada na :ref{id="print-cover-imposition"}: contracapa, orelhas, marcas de vinco, sangria, vernizes e uma **lombada calculada automaticamente** pelo número exato de páginas do livro e pela espessura real do papel escolhido. Se você trocar o papel ou acrescentar vinte páginas ao manuscrito, a largura da lombada e a posição do texto na lombada se recalculam sozinhas, podendo manter versões distintas (por exemplo, *Brochura* e *Capa dura*) com ISBN, código de barras e especificações técnicas próprios no mesmo projeto.

## O livro como objeto físico: a visualização Folio 3D

Uma diagramação é um conjunto de planos em duas dimensões, mas um livro pronto é um objeto tridimensional com peso, textura e luz. A visualização **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) — construída sobre WebGL2 — pega exatamente as mesmas páginas que você acabou de diagramar e as encaderna sobre uma mesa virtual em tempo real.

:index{term="Folio 3D!lupa"}:index{term="papéis físicos (Folio)"}No Folio você folheia página por página arrastando o canto, observa a curvatura real das folhas junto à lombada, ativa a lupa conta-fios para conferir uma tipografia ou microtexto, reproduz vídeos diretamente sobre a folha e verifica se uma ilustração atravessa bem a medianiz. A :ref{id="paper-stocks"} resume os **sete papéis físicos** simulados pelo Folio — de papel Bíblia de 40 g/m² a papelão rígido de 1250 g/m²: cada um altera a opacidade, o brilho superficial e a espessura real do bloco de folhas.

:index{term="cadernos (:::paper)"}Você também escolhe entre encadernação brochura (*perfect*), capa dura de lombada reta ou arredondada, espiral, grampo ou livro cartonado, intercala cadernos em outro papel com `:::paper{…}` (por exemplo, lâminas fotográficas em couché brilho dentro de um romance em papel pólen) e ajusta mesa e iluminação de estúdio para ver como vernizes e tintas metálicas reagem ao movimentar o livro.

:::callout{type="try"}
Clique na aba **Folio 3D** na barra superior do Sandbox. Arraste um canto para virar páginas, incline o livro com o botão direito e repare no brilho metálico do ouro `PANTONE 871 C` na capa e nos fios deste guia. Depois abra **Design › Folio** e mude o papel para *Pólen / volume* para notar na hora como mudam a espessura da lombada, a opacidade da folha e o tato visual do exemplar.
:::

## Lista de checagem antes de enviar um PDF/X à gráfica

Ao concluir o design e preparar a arte final para a oficina, repasse estes cinco pontos em **Exportar › Preparação para gráfica** ou via `postext pdf --pdfx`:

1. **Perfil de cor e intento de renderização:** selecione o perfil ICC pedido pela gráfica (*FOGRA39* para couché europeu, *PSO Uncoated* para não revestido ou *GRACoL* nas Américas) e confirme se o limite total de tinta (*TAC*) respeita o teto recomendado.
2. **Sangria e marcas de corte:** ative `page.cutLines` e verifique se folhas de parte, capas, faixas de abertura e lâminas sangradas avançam 3 mm além do corte final.
3. **Preto puro no texto corrido:** confira na tabela de tintas se o texto principal separa exclusivamente na chapa `K` com sobreimpressão, evitando texto preto em quatro chapas.
4. **Separações de tintas especiais e vernizes:** abra o inspetor de tintas do Sandbox e ligue ou desligue cada chapa (C, M, Y, K e `PANTONE 871 C`) para confirmar que só os elementos previstos vão na tinta especial.
5. **Folha de capa e espessura real:** exporte a folha com `postext cover` depois de fixar o papel real em `folio.paper` para que a largura da lombada bata no décimo de milímetro com a encadernação definitiva.

## Declarar tintas metálicas e vernizes na configuração

No Postext, uma tinta especial com acabamento próprio é declarada direto na paleta corporativa; assim cada elemento que usa esse token herda automaticamente a chapa no PDF/X e o brilho físico no Folio 3D:

:::callout{type="syntax" title="Tinta especial metálica na paleta"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Intercalar papéis e usar o Folio 3D via código

Para acrescentar um caderno fotográfico ou folhas de guarda em outro papel dentro do mesmo livro, basta envolver esse trecho com `:::paper` indicando tipo e gramatura (por exemplo, `coatedGloss` de 170 g/m²): no Folio 3D você verá o brilho, a opacidade e a espessura mudarem exatamente naquelas folhas. E se quiser exibir uma prévia 3D interativa na loja da editora ou em um catálogo on-line, o pacote independente `postext-folio` monta qualquer `.postext` em poucas linhas de JavaScript sobre WebGL2, com controles de câmera, iluminação, lupa de inspeção e abertura realista de páginas diretamente no navegador do visitante, sem plugins nem renderização no servidor.

:::callout{type="concept" title="PDF/X-1a ou PDF/X-4 para a sua gráfica?"}
Escolha **PDF/X-4** sempre que a gráfica trabalhar com fluxos modernos: preserva transparências nativas, camadas e cores com perfil ICC incorporado. Recorra ao **PDF/X-1a** apenas quando uma oficina clássica exigir transparências achatadas e CMYK estrito; o Postext gera ambos os padrões sem alterar seu livro.
:::

## Prova em tela (*soft-proofing*) e encadernações 3D

:index{term="prova em tela (soft-proofing)"}O Sandbox oferece uma **prova em tela** compartilhada entre Canvas e Folio 3D que simula o branco do papel, o preto real em papel não revestido e a gama do perfil ICC escolhido, permitindo isolar cada chapa (C, M, Y, K e tintas especiais) antes de imprimir.

:index{term="Folio 3D!encadernações"}O Folio 3D reproduz cinco sistemas reais de encadernação conforme `production` e `folio`: **brochura fresada**, **capa dura** (lombada reta ou arredondada), **grampo canoa**, **espiral** e **livro cartonado**, revelando no ato como o verniz brilho e o ouro metálico respondem à mudança de luz.

Antes de aprovar a tiragem definitiva, revise também a abertura real junto à lombada, confira com a lupa integrada se legendas e microtextos estão legíveis em escala 1:1 e baixe o PDF de capa com as marcas de vinco já calculadas para a encadernação.

### Fechamento e arquivamento da arte final

Antes de confirmar o pedido à gráfica, rode **Verificações** com o perfil de preflight ativo até zerar os alertas e arquive junto ao PDF/X definitivo o pacote `.postext` completo com fontes, perfis e recursos originais: assim qualquer reimpressão, ajuste de tiragem ou tradução futura reproduzirá exatamente o mesmo exemplar físico.
