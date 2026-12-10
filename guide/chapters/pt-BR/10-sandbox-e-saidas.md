:::part{number="IV" title="Da tela à gráfica" palette="band=#c0452f"}
10. O Sandbox e as saídas digitais
11. Pré-impressão, acabamentos e o livro em 3D
12. Fluxos profissionais, automação e comunidade
:::

# O Sandbox e as saídas digitais {#output lead="O Sandbox reúne em uma só janela o manuscrito, o design e seis visualizações ao vivo. Dessa mesma árvore geométrica nascem as saídas digitais do Postext: Canvas interativo, HTML acessível, PDF etiquetado com formulários e EPUB 3." summary="Interface do Sandbox, as seis visualizações, Canvas, HTML, PDF/UA e EPUB 3"}

Embora o Postext seja um motor programável que pode ser incorporado a qualquer aplicação ou executado em servidor, o jeito mais intuitivo de aprendê-lo e projetar um livro é o **Sandbox**:index{term="Sandbox"} em **postext.dev**. Não exige instalação nem conta de usuário: o motor roda integralmente no navegador, os projetos ficam salvos localmente no seu equipamento e cada ajuste aparece na hora na página real.

Nesta quarta parte passamos da composição pura à entrega final. Começamos percorrendo o ambiente interativo do Sandbox e as quatro saídas digitais que nascem da mesma árvore virtual — Canvas, HTML acessível, PDF/UA com formulários e EPUB 3 fixo ou fluido —, antes de entrar na pré-impressão profissional para gráfica.

## Um passeio visual pelo Sandbox

Como mostra a :ref{id="sandbox-ui"}, a interface se organiza em torno de três áreas sincronizadas entre si:

- **Barra de atividades (esquerda):** reúne sete painéis especializados — **Livros** (gestão de projetos, presets de exemplo e importação de `.postext`, `.docx` e `.idml`), **Capítulos** (estrutura e reordenação), **Texto** (editor Markdown com barra de ferramentas, busca global e desfazer por capítulo), **Design** (mais de quinhentos parâmetros agrupados e filtráveis), **Recursos** (figuras, tabelas, áreas seguras e fontes), **Verificações** (auditoria contínua com salto direto a cada aviso) e **Exportar** (download de saídas e links compartilháveis).
- **Editor sincronizado (centro-esquerda):** realça a sintaxe do Postext, indica o capítulo ativo e lembra a posição do cursor em cada arquivo. Um clique sobre qualquer linha da visualização posiciona imediatamente o cursor do editor naquela frase exata.
- **Visualizador com seis abas (direita):** permite alternar em um clique entre **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** e **SCORM** sem sair do capítulo em edição.

O Sandbox oferece ainda dois modos complementares sobre o visualizador: o modo **Conteúdo** (editar palavras, números e referências) e o modo **Design** (clicar diretamente em um título, cabeço, boxe ou quadro de página composta para abrir seus ajustes ou arrastar sua geometria em milímetros). Também funciona em celulares e tablets com painéis deslizantes para revisar rascunhos de qualquer lugar.

:::callout{type="concept" title="Um componente incorporável no seu site" placement="top"}
:index{term="postext-sandbox (React)"}O Sandbox não é um site fechado: ele é publicado como o pacote React `postext-sandbox`, de modo que qualquer plataforma editorial, portal educativo ou CMS pode incorporar o editor completo com seus próprios estilos, idiomas e presets sem depender de servidores externos.
:::

## Quatro saídas digitais a partir de uma única árvore (VDT)

A maior dor de cabeça da edição multicanal é manter sincronizadas a versão impressa, a versão web e o livro digital. No Postext esse problema desaparece porque todos os renderizadores leem a mesma Árvore Virtual do Documento (VDT), como sintetiza a :ref{id="output-targets"}.

### Canvas: edição instantânea ao vivo

:index{term="Canvas (renderizador)"}O renderizador de **Canvas** desenha cada página diretamente na tela do navegador usando as coordenadas reais da VDT. Suporta zoom de até 400%, visualização em páginas duplas enfrentadas, sobreposição da grade de linhas de base, marcas de corte e prévia de tintas especiais. É o mesmo renderizador que alimenta as texturas nítidas do Folio 3D e gera imagens JPEG ou PNG a partir de scripts.

### HTML: leitura web sem atritos

:index{term="HTML (renderizador)"}O renderizador **HTML** converte a VDT em marcação semântica limpa — encapsulada em *Shadow DOM* quando incorporada a uma aplicação — com dois modos de leitura: **visão fiel à página** (reproduz as colunas e a composição original) e **leitura contínua adaptável** (ideal para celulares, com controle de tamanho de letra e tema claro ou escuro). Em HTML os vídeos tocam diretamente, os links são clicáveis sem gerar códigos QR impressos e os exercícios permitem responder e autocorrigir ao vivo.

### PDF acessível (PDF/UA) e formulários interativos

O pacote `postext-pdf` constrói o arquivo **PDF** diretamente das métricas reais da VDT — sem jamais passar pelo recurso «Imprimir para PDF» do navegador. Isso garante controle total sobre fontes incorporadas (com subconjuntos automáticos WOFF2/TrueType/OpenType para manter arquivos leves), vetores SVG nativos, links internos no sumário, marcadores de navegação e precisão submilimétrica.

Além disso, todo PDF gerado pelo Postext já nasce **acessível por padrão (PDF/UA-1)**:index{term="PDF!acessível (PDF/UA)"} inclui árvore completa de tags estruturais (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), ordem real de leitura, idioma do documento, textos alternativos em imagens e fórmulas, e marca cabeços repetidos e pontos-guia como artefatos para que leitores de tela nunca interrompam a leitura em voz alta.

Quando o documento é uma ficha administrativa, uma prova ou um questionário, chips interativos com atributo `field` viram **campos preenchíveis nativos do PDF** (texto, números, caixas de seleção, listas suspensas e campos calculados que somam ou tiram médias automaticamente), desenhados com a exata tipografia e o estilo do livro.

### EPUB 3: layout fixo e livro fluido

O pacote `postext-epub` exporta arquivos **EPUB 3**:index{term="EPUB 3"} válidos e verificados em duas modalidades complementares comparadas na :ref{id="epub-renditions"}:

- :index{term="EPUB 3!layout fixo"}**Layout fixo (*Fixed Layout*):** preserva cada página, coluna, figura, dupla e letreiramento de quadrinhos tal como no papel. É a escolha natural para manuais ilustrados, livros didáticos com páginas compostas, revistas, livros infantis e quadrinhos (com leitura guiada quadro a quadro).
- :index{term="EPUB 3!livro fluido"}**Livro fluido (*Reflowable*):** recompõe a estrutura semântica para que o leitor escolha corpo, família tipográfica, margens e modo noturno em qualquer aparelho de tinta eletrônica ou tablet, preservando notas pop-up, tabelas, matemática, sumário interativo e exercícios respondíveis com avaliação imediata.

:::callout{type="try"}
Na barra superior do Sandbox, clique em **EPUB 3** para inspecionar este próprio guia alternando entre *Layout fixo* e *Fluido*. Depois abra **Exportar** e note que você pode baixar qualquer saída — inclusive o arquivo aberto `.postext` — em um único clique.
:::

## Formulários interativos e campos calculados no PDF

:index{term="formulários no PDF"}Em manuais técnicos, cadernos de laboratório, fichas administrativas ou provas, um livro impresso muitas vezes precisa de campos preenchíveis no computador. No Postext não é preciso abrir o Acrobat depois para desenhar caixinhas à mão: qualquer marca `:chip` com atributo `field` se transforma em campo AcroForm nativo do PDF.

```markdown {title="formulario.md"}
Nome: :chip[ ]{field="nome"}
Unidades: :chip[0]{field="unid"}
Preço: :chip[12]{field="preco"}
Total: :chip[0]{calc="unid*preco"}
```

Os campos suportam texto livre, números, caixas de seleção, menus de opções e fórmulas automáticas (`sum`, `avg`, `min`, `max` ou expressões aritméticas) recalculadas sozinhas no Acrobat, no Firefox e na maioria dos leitores modernos, desenhadas com a mesma família tipográfica e paleta do livro.

## Acessibilidade real sem esforço extra

:index{term="acessibilidade (EAA)"}Cumprir normas de acessibilidade como a EAA europeia e o padrão **PDF/UA-1** costuma exigir horas de etiquetagem manual após exportar de ferramentas clássicas. No Postext a acessibilidade nasce direto do modelo semântico do documento:

- Cada nível de título gera sua tag `H1`–`H6` e sua entrada na árvore de marcadores do PDF.
- Listas, tabelas com cabeçalhos, notas de rodapé, citações e figuras recebem tags estruturais e texto alternativo (`altText`).
- Fórmulas matemáticas e partituras musicais incluem descrições legíveis, enquanto cabeços repetidos, fólios e pontos-guia do sumário são declarados como artefatos para não interromper a leitura em voz alta. Tudo isso é verificado continuamente antes da exportação, garantindo conformidade sem retrabalho em ferramentas externas.

## Incorporar o Sandbox ou o visualizador na sua aplicação

Se você desenvolve uma plataforma web — um CMS editorial, uma ferramenta de documentação ou um portal educativo —, pode incorporar tanto o visualizador leve (`postext-viewer`) quanto o editor completo (`postext-sandbox`) com um único componente React:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function EditorLivro() {
  return (
    <PostextSandbox
      locale="pt-BR"
      initialMarkdown={capitulo}
    />
  );
}
```

O componente roda integralmente no navegador do usuário, respeita o idioma escolhido e permite injetar seus presets corporativos, coleções de fontes e rotinas de salvamento no seu servidor.

## Compartilhar rascunhos e gerar imagens por script

Além de incorporar o Sandbox completo, o ecossistema oferece utilitários leves para fluxos web do dia a dia:

- **Links permanentes e projetos compartilhados:** o Sandbox carrega um preset e um idioma por parâmetros na URL (como `preset=meu-livro` e `lang=pt-BR`), permitindo enviar uma prova revisável por e-mail em um único link.
- **Imagens de página via scripts:** qualquer ambiente com Node, Bun ou Deno pode renderizar capas, miniaturas de catálogo ou páginas de amostra em JPEG ou PNG na resolução desejada com `postext images` ou chamando `renderPage()` sobre um canvas no servidor.

:::callout{type="concept" title="Mesma geometria na tela, no servidor e na gráfica"}
Tanto o visualizador web quanto o script de servidor e o exportador gráfico consomem exatamente a mesma VDT: uma capa gerada no servidor coincide no pixel com a página 1 do PDF final.
:::

## Validação prévia antes de publicar nas lojas

Os arquivos de `postext epub` incluem manifesto OPF 3.0, navegação XHTML, metadados de acessibilidade e fontes incorporadas válidas para passar no **EPUBCheck** de primeira em lojas digitais e bibliotecas. Antes de entregar a edição final, vale abrir o EPUB gerado em ao menos dois leitores distintos (tablet e tinta eletrônica) e confirmar no painel **Verificações** que todas as figuras trazem texto alternativo e bom contraste.

Com as saídas digitais resolvidas a partir de um único cálculo, o capítulo seguinte aborda o salto para o papel físico: pré-impressão PDF/X, tintas metálicas, facas de corte, capas com lombada automática e simulação fotorrealista no Folio 3D.
