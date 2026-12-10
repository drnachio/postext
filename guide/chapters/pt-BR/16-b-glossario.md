# Glossário essencial {style="glossary" summary="Termos-chave de tipografia editorial e do motor Postext"}

**Afinidade (*affinity*).** Valor (`upstream` ou `downstream`) que define em qual extremidade visual cai um cursor quando um índice UTF-16 coincide com uma quebra automática ou mudança de direção bidirecional.

**Âncora de texto.** Objeto JSON (`TextAnchor`) com o intervalo UTF-16, o texto e até 32 caracteres de contexto de cada lado para reencontrar marcas após revisões.

**Área segura (`safeArea`).** Retângulo sobre uma fotografia ou quadro que protege o motivo principal para que o motor recorte bordas sem atingir o essencial.

**Árvore Virtual do Documento (VDT).** Representação intermediária e imutável de um livro diagramado, com coordenadas exatas para cada linha, glifo e figura. Todas as saídas leem a mesma VDT.

**Burasagari (pontuação pendente).** Regra tipográfica japonesa que permite pendurar uma vírgula ou um ponto ligeiramente fora da margem final da linha para preservar a densidade uniforme.

**Cabeço vivo (*running head*).** Linha superior que exibe o título do livro nas páginas pares e o capítulo nas ímpares por meio de marcadores como `{chapterTitle}`.

**Capitular (*drop cap*).** Letra inicial de capítulo em corpo grande que ocupa várias linhas do primeiro parágrafo (via `dropCap`), muitas vezes seguida de palavras em versaletes.

**Colofão.** Nota editorial no início ou no fim de um livro que registra as tipografias usadas, os dados de produção e a licença da edição.

**Conector dinâmico (`connector`).** Linha reta, cotovelo ortogonal ou árvore vetorial que une dois quadros ou um quadro a um ponto de imagem em uma página composta e permanece conectada mesmo quando o texto muda de altura.

**Configuração em camadas.** Mecanismo que separa os ajustes comuns do livro (`config`) das pequenas diferenças próprias de cada idioma ou escrita (`localized.<idioma>.config`) dentro de um mesmo arquivo `.postext`.

**Cor da parte (`band`).** Token dinâmico redefinido em cada `:::part` com `palette` que tinge folhas de rosto de parte, faixas, subtítulos, fólios e citações daquela seção.

**Corte (*trim*).** Tamanho físico final do livro depois de passar pela guilhotina da gráfica (por exemplo, 210 × 280 mm neste guia).

**CSL (*Citation Style Language*).** Padrão aberto usado pelo `postext-citeproc` para formatar citações bibliográficas (`[@chave]`) e listas de referências segundo normas como APA, Chicago ou IEEE.

**Diagramação antecipada (*Layout Ahead*).** Via rápida do editor (`createPageEditor`) que recalcula o parágrafo ativo em cerca de 8 ms enquanto o Web Worker recompõe o capítulo.

**Diagramação de edição (`editing: true`).** Modo de composição de `PostextContent` que preserva espaços finais pendentes (`hangingSpaces`), espaços iniciais e parágrafos ou trechos vazios de exercícios como paradas reais de cursor ao escrever sobre a página.

**EPUB 3 (fixo e fluido).** Padrão aberto de livro digital. No modo *fixo* reproduz fielmente a página dupla impressa; no modo *fluido* permite que o leitor ajuste corpo, fonte e margens em qualquer aparelho.

**Espessura do papel.** Calibre físico real de uma folha medido em micrômetros (µm). Combinado ao número de páginas determina a largura exata da lombada na capa gráfica e no Folio 3D.

**Faca de corte (`diecut`).** Corte físico ou janela vazada em uma ou mais folhas, definida em `dieCuts` para que o texto contorne a abertura e o PDF leve a chapa técnica `CutContour`.

**Faixa de abertura.** Banda superior declarativa que abre cada capítulo com número, cartola, título e abertura sangrados na cor da parte.

**Flutuante.** Figura, tabela, vídeo ou boxe citado com `:ref{id="…"}` que o motor posiciona no primeiro espaço disponível após sua menção, nunca antes da frase que o chama.

**Fluxo contínuo.** Composição em que parágrafos, listas, notas e flutuantes avançam automaticamente de uma coluna e página para a seguinte, em contraste com páginas compostas por modelos.

**Fólio e Folio 3D.** *Fólio* é o número impresso de uma página. **Folio 3D** é também o visualizador tridimensional em WebGL2 que simula papel, gramatura, encadernação, facas, tintas metálicas e luz de estúdio.

**Furigana (ruby).** Anotação fonética pequena posicionada sobre ou ao lado de um ideograma japonês para indicar sua leitura, escrita no Postext com a sintaxe `{kanji|leitura}`.

**Grade de linhas de base.** Ritmo vertical comum baseado na entrelinha do corpo sobre o qual se assentam todas as linhas de texto para ficarem alinhadas entre colunas e através do papel.

**Hifenização (*hyphenation*).** Divisão automática de palavras no fim da linha conforme as regras do idioma para evitar vãos no texto justificado.

**IDML.** Formato aberto baseado em XML do Adobe InDesign que o Postext consegue exportar (para acabamento em estúdio) e inspecionar ao migrar livros existentes.

**Kashida.** Alongamento caligráfico dos traços de ligação entre letras árabes que permite justificar linhas sem dividir palavras nem abrir espaços artificiais.

**Kinsoku.** Conjunto de regras tipográficas do chinês e do japonês que proíbem abrir uma linha com sinais de fechamento ou encerrá-la com sinais de abertura.

**Knuth–Plass.** Algoritmo de programação dinâmica (em WebAssembly) que avalia cada parágrafo com caixas, colas e penalidades para escolher quebras de linha uniformes.

**Lâmina (`plate`).** Ilustração em página própria (ou com sangria total sem cabeços nem fólios) após sua citação.

**Lombada automática.** Largura da lombada calculada a partir das páginas reais, da espessura do papel (`folio.paper`) e da encadernação (`production`).

**Loop de convergência.** Ciclo (no máximo cinco voltas) em que o Postext posiciona blocos, detecta conflitos e aplica o ajuste de menor custo até estabilizar a geometria.

**Mancha tipográfica.** Sensação visual de densidade uniforme (cinza tipográfico) que um bloco de texto bem composto transmite quando o espaçamento e a entrelinha mantêm ritmo constante sem fendas brancas.

**Marcadores dinâmicos.** Etiquetas entre chaves (`{chapterTitle}`, `{pageNumber}`, `{attr.lead}`) que preenchem capas, aberturas e cabeços a partir do manuscrito.

**Margens espelhadas (`mirror: true`).** Regra que interpreta as margens como *interna* (lombada) e *externa* (corte), invertendo-as entre páginas pares e ímpares.

**Medianiz (*gutter*).** Espaço em branco que separa duas colunas vizinhas dentro de uma página, ou a margem central junto à dobra da lombada em uma página dupla aberta.

**Medida.** Largura útil de uma coluna de texto. Para leitura longa e descansada convém mantê-la entre 45 e 75 caracteres por linha.

**OffsetMap.** Mapa serializável em JSON devolvido por `applyEdits()` que permite transferir qualquer posição UTF-16 (cursores, seleções ou pontos de leitura) de uma revisão anterior para a nova com `mapOffset()`.

**Órfã, viúva e linha curta (*runt*).** Os três defeitos clássicos: primeira linha isolada no pé, última linha isolada no topo e palavra curta pendurada no final do parágrafo.

**Overscan.** Páginas vizinhas acima e abaixo da área visível que o `postext-viewer` mantém pintadas (duas por padrão) para rolar com fluidez sob memória controlada.

**Pacote `.postext`.** Arquivo ZIP aberto e autossuficiente que reúne `preset.json`, capítulos Markdown por idioma, recursos gráficos, fontes tipográficas e textos de capa (`cover.md`).

**Página composta.** Página regida por um modelo (`pageTemplates`) com quadros nomeados (`:::frame`), grades repetíveis e conectores, onde a forma mora na configuração e o texto no Markdown.

**Paridade (verso e recto).** Posição de uma página em um livro aberto: páginas pares (**verso**) caem sempre à esquerda e páginas ímpares (**recto**) à direita.

**PDF/UA e PDF/X.** Dois padrões gerados pelo Postext: **PDF/UA** garante acessibilidade para leitores de tela; **PDF/X** prepara o arquivo para gráfica com ICC, CMYK, sangria e tintas especiais.

**PostextViewer (`postext-viewer`).** Pacote oficial do visualizador incorporável de páginas que virtualiza a pintura em canvas por janela deslizante, traduz seleções e cliques em intervalos Markdown e suporta marcas, camadas e edição ao vivo.

**Preflight.** Auditoria automática pré-impressão que verifica resolução de imagens (300 dpi), espaço de cor, preto puro no texto, sangrias e fios finos antes da exportação.

**Sangria (*bleed*).** Margem externa de 3 mm além da linha de corte final para que fundos, faixas e fotografias cheguem à borda guilhotinada sem filetes brancos.

**SCORM.** Padrão de cursos interativos compatível com o **Moodle**, gerado pelo Sandbox a partir de livros com exercícios `:::exercise`.

**Slot de design.** Composição vetorial declarativa (caixas, fios, imagens e textos com marcadores) usada em capas, aberturas, folhas de parte e cabeços vivos.

**Sobreimpressão (*overprint*).** Regra de pré-impressão pela qual uma tinta (como o preto do texto ou um verniz) imprime sobre o fundo em vez de vazá-lo, evitando halos brancos de registro.

**TapesKey.** Identificador de capítulo no worker (`createLayoutWorker`) que grava medições por parágrafo e reutiliza páginas intactas sem piscadas em `setDocument()`.

**TextRect.** Fragmento de geometria devolvido por `rangeRects()` para cada trecho contínuo de linha, com sua caixa `rect`, polígono exato `quad` (para rotação ou vertical), `baseline` e corpo `fontSize`.

**Tinta especial (*spot ink*).** Tinta independente da escala CMYK (como `PANTONE 871 C` neste guia) que viaja em chapa própria `Separation` no PDF/X.

**Verificações (painel).** Auditoria ao vivo do Sandbox — equivalente a `postext check` — que aponta estouros, contraste insuficiente, imagens de baixa resolução ou quadros sobrepostos com salto ao Markdown.

**Verniz localizado (*varnish*).** Acabamento gráfico (brilho, acetinado ou fosco) aplicado em área específica, que viaja em chapa própria e reage à luz no Folio 3D.

**Verovio.** Biblioteca de gravação musical vetorial integrada sob demanda ao Postext para compor partituras escritas em ABC, MusicXML, MEI ou Humdrum com quebras automáticas de sistemas.

**WebMCP.** Interface de ferramentas do Sandbox que permite a um agente de inteligência artificial inspecionar, corrigir, auditar e editar livros ao vivo dentro do navegador com histórico de desfazer e confirmação prévia.
