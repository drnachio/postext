# Quadrinhos, partituras e exercícios interativos {#comics lead="À primeira vista, uma história em quadrinhos, uma partitura musical e um caderno de exercícios parecem distantes de um motor de texto. Ainda assim, os três compartilham a mesma essência: conteúdo estruturado em texto puro ao qual o Postext aplica regras precisas de letreiramento, gravação e correção." summary="Tiras e páginas de quadrinhos, notação musical com Verovio, doze exercícios e SCORM"}

:index{term="Verovio (partituras)"}Um dos traços que diferenciam o Postext de qualquer outro motor editorial é compreender publicações que combinam narrativa com outras linguagens visuais: os quadrinhos, a música escrita e o material didático interativo. Nos três casos preserva-se intacta a disciplina do motor: ilustrações e estilos ficam nos recursos e na configuração, enquanto roteiro, notas musicais e questões com respostas ficam no Markdown do capítulo.

## Quadrinhos: quadros, balões e tradução sem retoques

Na produção tradicional de quadrinhos, traduzir uma obra para outro idioma obriga a apagar manualmente o texto desenhado sobre a arte e refazer o letreiramento de cada balão em um software gráfico. O Postext inverte por completo esse fluxo:index{term="quadrinhos"} partindo de **ilustrações limpas sem texto**.

:index{term="tiras de quadrinhos (:::strip)"}Sobre cada arte marcam-se uma única vez sua área segura de recorte, a posição da boca de cada personagem que fala e as zonas de rosto que os balões devem respeitar. Depois, o roteiro é escrito no capítulo dentro de `:::page` (para página inteira) ou `:::strip` (para uma tira flutuante dentro de um artigo), dividindo a grade com uma sintaxe compacta como `30 [30 | 20 | *] / *` e listando cada fala em uma linha (`editor: …`, `sfx: …`).

O motor letreira:index{term="letreiramento"} todos os balões em um corpo uniforme, forma contornos ovais equilibrados, aponta o rabicho para a boca do falante, une falas seguidas do mesmo personagem em balões duplos e **nunca encolhe a letra** para forçar um texto longo. Em edições árabes ou japonesas (mangá), inverte automaticamente a ordem de leitura da direita para a esquerda — e até letreira na vertical — sem tocar em uma única ilustração.

A tira da :ref{id="guide-strip"} foi letreirada ao vivo na composição deste capítulo: as três imagens não têm palavras e os diálogos são três linhas de Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Tira letreirada automaticamente pelo Postext. As três ilustrações sem texto são compartilhadas entre idiomas; os balões e a onomatopeia nascem de três linhas no Markdown deste capítulo." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: A tradução para alemão passou uma linha na página 212!
::panel{art=strip-screen}
designer: Calma: ajustamos o parágrafo, não a página inteira.
::panel{art=strip-book}
sfx: PLAF!
:::

## Partituras musicais gravadas a partir de texto

A **notação musical**:index{term="notação musical"} também é escrita diretamente no capítulo em blocos delimitados, exatamente como um trecho de código. O Postext aceita quatro formatos padrão da comunidade musical:

- **ABC:** compacto, legível e rapidíssimo de digitar para melodias, métodos e cancioneiros.
- :index{term="notação musical!ABC e MusicXML"}**MusicXML:** o formato de intercâmbio exportado por MuseScore, Dorico, Sibelius e Finale.
- **MEI:** o padrão acadêmico para edições críticas e musicologia.
- **Humdrum:** muito difundido em análise harmônica e repertório coral.

Internamente, o Postext utiliza o **Verovio** (o motor de gravação da Music Encoding Initiative) para gravar a partitura na largura exata da coluna, dividir peças longas em sistemas que saltam de coluna e página sem jamais cortar uma pauta e exportar cada nota como vetor puro com texto alternativo acessível. Além disso, o gravador musical só é carregado sob demanda quando o livro contém partituras, de modo que um romance nunca paga esse peso extra.

A melodia a seguir nasce de seis linhas de notação ABC escritas neste mesmo arquivo:

```abc {alt="Melodia breve em sol maior em compasso três por quatro"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Exercícios e cadernos: do papel à sala virtual

:index{term="edição do professor"}:index{term="gabaritos"}Compor manualmente um livro didático com atividades é uma das tarefas mais sujeitas a erros: as lacunas precisam ter a mesma largura para não entregar a resposta, as alternativas devem manter o estilo da coleção, o gabarito final precisa bater com cada enunciado e a edição do professor deve imprimir as respostas em tinta destacada.

No Postext, cada atividade é escrita dentro de um bloco `:::exercise` … `:::`:index{term="exercícios"} em um Markdown que qualquer professor entende na hora. Uma lista de caixas (`- [ ]` / `- [x]`) cria uma questão de múltipla escolha; palavras entre colchetes duplos (`[[resposta]]`) viram lacunas com traço medido; setas (`A -> B`) constroem exercícios de associação. A :ref{id="exercise-types"} resume os **doze tipos de exercício** suportados pelo motor, incluindo caça-palavras, cruzadinhas e operações aritméticas armadas geradas automaticamente.

Os três blocos abaixo são exercícios reais sobre este guia. No PDF saem prontos para responder a lápis; na visualização HTML e no EPUB você pode respondê-los e conferir o acerto na hora:

:::exercise{level=1}
Qual elemento é sempre definido na configuração do Postext e nunca dentro do Markdown de um capítulo?

- [ ] O texto dos títulos e parágrafos
- [x] A cor da faixa de cada parte
- [ ] Qual figura uma frase menciona
:::

:::exercise{bank level=2}
Complete as frases com o banco de palavras. Sobram dois termos:

1. Uma figura flutua para o primeiro espaço livre após sua [[citação]].
2. O algoritmo Knuth–Plass avalia o parágrafo [[inteiro]].
3. Uma página composta se apoia em um [[modelo]].

::bank[margem | coluna]
:::

:::exercise{level=2}
Relacione cada formato de saída ao seu destino natural:

- PDF/X -> Gráfica profissional
- EPUB 3 -> Leitor digital
- SCORM -> Plataforma educacional
:::

## Gabaritos, edição do professor e cursos SCORM

:index{term="exercícios!dicas e gabaritos"}Todo exercício corrigível gera seu **gabarito** (com dicas `:::hint` e explicações `:::solution`). Um único ajuste decide onde as respostas aparecem: ocultas, logo abaixo, ao final do capítulo, em um capítulo final `:::solutions` ou sobrepostas em cor para produzir uma **edição do professor** sem duplicar arquivos.

Em HTML e EPUB o aluno responde na tela com correção imediata e suporte a leitores de tela. Para plataformas como o **Moodle**, a visualização **SCORM**:index{term="SCORM"} empacota o livro como curso padrão que registra páginas visitadas, pontuação e tentativas preservando o layout impresso.

:::callout{type="try"}
Mude para a visualização **HTML** na barra superior do Sandbox e responda aos três exercícios desta página. Clique em *Verificar* para ver a correção interativa e volte depois para **PDF** para comparar com a versão impressa.
:::

## Como escrever uma tira de quadrinhos no Markdown

Embora a tira da :ref{id="guide-strip"} pareça obra de um letrista, seu código ocupa oito linhas: `split` divide a largura em três quadros (`* | * | *`), `::panel` vincula cada arte sem texto e cada falante usa sua âncora:

```markdown {title="tira-exemplo.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: Passou uma linha!
::panel{art=strip-screen}
designer: Ajustamos o parágrafo.
::panel{art=strip-book}
sfx: PLAF!
:::
```

:index{term="quadrinhos!balões e tipos"}Os tipos de balão vão entre chaves junto ao falante — `maya{whisper}:` (sussurro), `maya{thought}:` (pensamento), `maya{shout}:` (grito) ou `caption:` (legenda) — sem alterar a geometria nem a arte original.

## Como escrever exercícios com dicas e soluções

Um bloco `:::exercise` aceita nível (`level=1..3`), banco `::bank[…]` e blocos `:::hint` e `:::solution`:

```markdown {title="exercicio-exemplo.md"}
:::exercise{level=2}
Complete: o parágrafo se quebra [[inteiro]].
:::hint
Lembre como trabalha o Knuth–Plass.
:::
:::solution
O Knuth–Plass avalia o parágrafo todo.
:::
:::
```

## Publicar um livro didático como curso no Moodle

Para equipes docentes e editoras escolares, passar do papel à sala virtual costuma exigir diagramar duas vezes o mesmo conteúdo. Com a exportação **SCORM** do Postext, o pacote gerado preserva intacta a estética do livro — tipografias, figuras vetoriais, fórmulas matemáticas, partituras e páginas compostas — enquanto acrescenta rastreio padrão SCORM 1.2 / 2004: progresso de páginas visitadas, nota ponderada dos exercícios, controle de tentativas e retorno acessível por teclado e leitor de tela.

:::callout{type="concept" title="Um só manuscrito, quatro produtos editoriais"}
A partir de um único caderno em Markdown você entrega de uma vez o **livro impresso do aluno**, a **edição impressa do professor** com soluções em cor, o **EPUB 3 interativo** e o **curso SCORM** para o ambiente virtual.
:::

## Personalizar estilos de quadrinhos, música e exercícios

Cada um desses três formatos especiais herda a identidade visual da sua publicação pelo seu bloco dedicado na configuração, sem necessidade de editar capítulos:

- **Em quadrinhos (`comics`):** você define a fonte e o corpo únicos de letreiramento (`lettering`), os estilos de balão (diálogo, pensamento, sussurro, grito e onomatopeia `sfx`), a largura das calhas entre quadros e a direção artística (`artDirection: "rtl"` para mangá).
- **Em música (`scoreStyle`):** você escolhe a fonte de gravação musical (Bravura, Leland ou Petaluma), o tamanho da pauta em milímetros, a numeração de compassos e o espaçamento entre sistemas.
- **Em exercícios (`exerciseStyles`):** você personaliza o selo numerado (quadrado, arredondado ou circular na cor da parte), os marcadores de múltipla escolha (círculos, caixas ou letras), a espessura dos traços de lacuna, os símbolos de dificuldade e a caixa do banco de palavras.

Assim, um livro de idiomas, um método de solfejo ou uma coleção de quadrinhos mantêm a mesma coerência estética do restante do catálogo editorial, sem exigir arquivos paralelos nem retoques manuais em cada nova reimpressão.

## Leitura guiada em EPUB e importação musical

:index{term="quadrinhos!leitura guiada EPUB"}Ao exportar quadrinhos para EPUB 3 fixo, o Postext aproveita as coordenadas de cada quadro para gerar **leitura guiada (*Guided View*)**: em telas pequenas o leitor avança quadro a quadro na ordem certa (ocidental ou mangá) sem dar zoom manual, mantendo intactos os balões letreirados e o ritmo dramático planejado pelo roteirista.

Da mesma forma, partituras criadas em MuseScore, Dorico ou Sibelius são salvas como recursos `score` em MusicXML ou MEI, citadas com `:ref{id="…"}` e numeradas com legenda própria e quebra automática de sistemas. Você pode ainda combinar trechos curtos em ABC para exemplos teóricos com movimentos inteiros em MusicXML no mesmo capítulo, garantindo consistência visual entre texto, símbolos musicais e exercícios de percepção auditiva.

Com páginas compostas, quadrinhos, partituras e exercícios interativos dominados, a Parte IV avança para a entrega profissional: o Sandbox, as saídas digitais, o PDF/X e o Folio 3D.
