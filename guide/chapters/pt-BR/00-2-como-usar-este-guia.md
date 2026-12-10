# Como usar este guia {style="front-double" toc="false"}

Este manual explica o que é o Postext, como ele funciona por dentro e como dominar suas ferramentas, desde escrever seu primeiro capítulo em Markdown até enviar um livro para a gráfica ou publicá-lo na tela.

:::callout{type="concept" title="Cinco percursos rápidos"}
- **Autores e documentação:** capítulos 1 e 3 (Markdown), 6 (figuras, tabelas e notas) e 10 (Sandbox e saídas).
- **Designers editoriais:** Parte II completa (capítulos 4 a 7) sobre grade, colunas, paletas e edições multilíngues.
- **Livros didáticos, quadrinhos e música:** capítulos 8 e 9 com modelos, letreiramento, partituras e exercícios interativos.
- **Pré-impressão e automação:** capítulos 11 e 12 sobre CMYK, tintas metálicas, Folio 3D, CLI, InDesign e agentes de IA.
- **Desenvolvedores e plataformas:** Parte V (capítulos 13 a 15) sobre `postext-viewer`, geometria, âncoras, edição, Node e CSP.
:::

## Um livro composto por si mesmo

Cada página à sua frente nasce de texto simples e uma única configuração: aberturas de parte em cinco cores, capitulares, cabeços, diagramas, quadrinho, partitura, exercícios e índices se recalculam no ato, sem ajustes manuais.

No Sandbox do [site oficial do Postext](https://postext.dev) você pode editar qualquer frase, trocar a paleta ou o tamanho da página e ver todas as colunas se reequilibrarem no instante, baixar seu `.postext` para o Folio 3D ou restaurar o original em um clique.

:::columnbreak

## Sobre esta edição

**Produção e tipografia.** Composto em *Fraunces* (títulos e capitulares), *Lora* (texto), *Bricolage Grotesque* (subtítulos), *Geist* (interface, tabelas e legendas) e *Geist Mono* (código), todas sob licença aberta SIL OFL. Os diagramas são SVGs vetoriais desenhados em escala unificada (4 u/mm) com texto nítido e selecionável no PDF final.

**Tinta especial e capa.** A cor ouro é declarada como tinta especial metálica `PANTONE 871 C`, e a capa física inclui reserva de verniz brilho e lombada calculada automaticamente pela espessura do papel no Folio 3D. Todas as definições de cor, margem e grade vivem separadas do texto, na configuração do livro.

:::callout{type="try" title="Como acompanhar os exemplos"}
Você encontrará boxes *Experimente no Sandbox* com testes breves sobre este próprio guia e blocos *No Markdown* com a sintaxe exata que gera cada resultado.
:::

## Código aberto e comunidade

O Postext e este guia são distribuídos sob **licença aberta MIT** para projetos pessoais, editoras comerciais ou plataformas educacionais. O código-fonte, os executáveis da CLI, a skill `postext-port`, a documentação, o livro de receitas e os fóruns vivem no [repositório oficial no GitHub](https://github.com/drnachio/postext), onde você pode consultar casos tipográficos, propor melhorias, relatar erros ou compartilhar seu arquivo `.postext`.
