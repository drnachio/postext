# Fluxos profissionais, automação e comunidade {#tools lead="O Sandbox é apenas uma porta de entrada. Em torno do motor convivem um formato de arquivo aberto, uma linha de comando veloz, pontes de ida e volta com Word e InDesign, agentes de inteligência artificial e uma comunidade aberta sob licença MIT." summary="Arquivo .postext, CLI, Word e InDesign, WebMCP, skill postext-port e roteiro"}

:index{term="WebMCP"}Quando uma equipe editorial ou um estúdio técnico adota o Postext em produção, precisa integrá-lo à rotina real: controle de versão no Git, autores entregando rascunhos no Word, designers refinando acabamentos no InDesign, servidores de integração contínua publicando um PDF a cada *commit* e assistentes de IA capazes de migrar catálogos inteiros com fidelidade sem violar as regras tipográficas nem quebrar o design da coleção.

## Um livro inteiro em um único arquivo: `.postext`

O centro de todo o ecossistema é o pacote **`.postext`**:index{term="formato de arquivo (.postext)"}, cuja estrutura e conexões estão resumidas na :ref{id="bundle-ecosystem"}. Na prática trata-se de um arquivo ZIP aberto, transparente e fácil de inspecionar, formado por quatro peças ordenadas:

- **`preset.json`:** o manifesto que reúne metadados, configuração compartilhada, camadas por idioma, tabelas e a lista ordenada de capítulos, recursos e fontes.
- **`chapters/<idioma>/*.md`:** capítulos em texto puro Markdown, ideais para revisar com `git diff` e editar em paralelo.
- **`resources/`:** diagramas SVG, fotografias, pôsteres de vídeo e masters PDF de impressão.
- **`fonts/` e `cover.md`:** arquivos de fontes (`.woff2`, `.ttf` ou `.otf`) incorporados ao pacote e os textos de contracapa e lombada que alimentam a capa gráfica e o Folio 3D.

Um mesmo arquivo `.postext` abre direto no Sandbox web, compila pelo terminal, carrega via código com `openBundle()` e pode ser compartilhado por e-mail ou repositório sem links quebrados nem fontes perdidas.

## A linha de comando (`postext`) e o modo vigilância

:index{term="linha de comando (postext)"}Para automatizar publicações ou trabalhar no seu editor preferido (VS Code, Neovim, Cursor ou Antigravity), o Postext oferece um **executável autônomo multiplataforma** (`postext`, disponível também via `npx postext-cli`). Não depende de nenhum navegador instalado: executa o motor completo e gera imagens, PDF/X, EPUB 3, HTML, DOCX ou IDML em segundos.

:index{term="modo vigilância (--watch)"}A :ref{id="cli-commands"} reúne os comandos essenciais. Destaca-se o modo **`--watch`**: mantém motor e fontes carregados em memória e, sempre que você salva um capítulo ou regenera `preset.json`, recompõe o livro inteiro em menos de um segundo e grava os JPEGs das páginas em revisão junto com todos os avisos de `check`, pronto para iterar com agilidade sem trocar de janela nem perder a posição.

:::callout{type="syntax" title="Fluxo rápido no terminal"}
```bash
# 1. Audita avisos no livro inteiro
postext check meu-livro/ --locale pt-BR

# 2. Diagrama ao vivo (páginas 6 a 9)
postext build meu-livro/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Exporta PDF/X e EPUB 3 fluido
postext pdf meu-livro/ --pdfx -o imp.pdf
postext epub meu-livro/ --reflow -o lv.epub
```
:::

## Convivência com Word (`.docx`) e InDesign (`.idml`)

Nenhuma editora migra da noite para o dia. Por isso o Postext dialoga nos dois sentidos com os formatos mais presentes no setor:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** importa rascunhos preservando títulos, ênfases, notas de rodapé, listas, imagens e tabelas sem perder a estrutura semântica. No sentido inverso, `postext docx` gera um documento Word com estilos reais e limpos para que um revisor trabalhe com controle de alterações e suas emendas voltem depois ao projeto.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` exporta o livro completo com páginas-mestras, grades, estilos de parágrafo e caractere, quadros encadeados, imagens e fontes — podendo preservar exatamente as quebras de linha do Postext (`--lines keep`) ou deixá-las fluir no compositor do InDesign (`--lines reflow`). Na direção contrária, `postext import-idml` analisa um pacote do InDesign e gera um inventário fiel de estilos, matérias, tintas especiais e recursos para planejar a migração limpa para o Postext sem carregar quadros manuais.

Essa ponte bidirecional evita escolher entre um mundo e outro: sua equipe redige e revisa em Markdown ou Word, diagrama automaticamente com o Postext e abre o `.idml` em estúdio apenas se um cliente exigir retoques pontuais.

## Agentes de IA: WebMCP e a skill `postext-port`

:index{term="skill postext-port"}O Postext foi projetado desde a origem para colaborar com agentes de inteligência artificial de duas formas complementares:

1. **WebMCP no Sandbox:** ao abrir o Sandbox em um navegador compatível, o editor expõe ferramentas estruturadas para que um assistente inspecione capítulos, corrija avisos do painel Verificações, ajuste parâmetros de design ou verifique páginas compostas em tempo real, sempre com histórico de desfazer e confirmação antes de qualquer ação destrutiva.
2. **A skill `postext-port`:** um conjunto aberto de guias, scripts de medição e validadores automáticos (`lint_project.py`, `composed_check.py`, `port_audit.py`) que ensina qualquer agente a converter um PDF, um arquivo Word ou um pacote InDesign em um projeto Postext limpo, conferindo cada página renderizada contra o original e garantindo que nenhum texto acabe escondido na configuração. O :ref{id="skill-tutorial"} mostra esse fluxo atuando em um livro real.

## Roteiro, valores e licença aberta

O Postext avança em quatro grandes fases resumidas na :ref{id="development-phases"}. O núcleo de composição, o formato enriquecido, o suporte multilíngue em cinco escritas, as páginas compostas, os quadrinhos, as partituras, os exercícios, a pré-impressão PDF/X e o Folio 3D já operam em produção. O que vem a seguir — notas marginais sincronizadas, texto dos dois lados de uma figura central e edição colaborativa — é desenhado e discutido abertamente em **github.com/drnachio/postext**.

O projeto guia-se por três princípios claros: **fidelidade ao ofício tipográfico** acima de atalhos rápidos, **legibilidade do formato e do código** para que qualquer livro continue abrindo daqui a vinte anos, e **abertura total sob licença MIT**, permitindo usar, adaptar e integrar o Postext livremente em projetos pessoais, editoras comerciais ou plataformas educacionais. Se quiser contribuir, abra uma *issue* com um caso tipográfico desafiador, compartilhe um design ou aprimore este próprio guia.

## Seu roteiro rápido para criar seu primeiro livro hoje

Se quiser passar da leitura à prática em menos de dez minutos, siga este caminho testado:

1. **Abra o Sandbox em postext.dev** e crie um projeto novo ou parta deste guia para experimentar sem medo (você sempre pode restaurar o original).
2. **Escolha um design base** (*Romance*, *Manual* ou *Revista*) e ajuste três constantes essenciais: tamanho de página, número de colunas e paleta de duas ou três cores.
3. **Escreva ou importe um primeiro capítulo** em Markdown enriquecido (ou arraste um `.docx` existente) aplicando títulos hierárquicos, uma figura citada com `:ref` e um boxe `:::callout`.
4. **Inspecione o livro inteiro em Canvas e Folio 3D:** revise cada página dupla, confira o painel **Verificações** até zerar os avisos e valide contraste e resolução.
5. **Exporte e salve seu `.postext`:** baixe o PDF pronto para gráfica, o EPUB 3 e o pacote aberto `.postext` para versionar no Git ou compartilhar com a equipe.

## Onde a comunidade agrega mais valor

O Postext cresce graças a perfis muito variados, e não é preciso programar para contribuir:

- **Tipógrafos e designers editoriais:** compartilhando regras tradicionais de outros idiomas, provas de livros reais, presets de coleção e propostas para refinar o equilíbrio de páginas e tabelas.
- **Editores e professores:** documentando demandas reais de livros didáticos, quadrinhos, partituras e cursos SCORM, ou revisando traduções da interface e da documentação.
- **Desenvolvedores:** atuando em *issues* abertas (incluindo `good first issue`), aprimorando adaptadores de Word e InDesign, somando testes de regressão visual ou criando integrações com plataformas web e fluxos editoriais.

Cada contribuição conta porque o design tipográfico mora nos detalhes reais: um sinal de pontuação, um novo idioma ou uma coleção exigente sempre revelam melhorias valiosas para toda a comunidade. Até compartilhar um pequeno trecho que reproduz um caso extremo em uma *issue* fortalece a suíte de testes de regressão visual e beneficia milhares de publicações.

:::callout{type="concept" title="Um formato pensado para durar décadas"}
Um livro no Postext é texto puro legível por humanos, JSON aberto e imagens padrão dentro de um ZIP sem criptografia nem amarras proprietárias. Aconteça o que acontecer com o software daqui a vinte anos, seus livros continuarão sendo seus e você poderá abri-los, lê-los, versioná-los no Git e recompô-los sem depender de ninguém.
:::

## Recursos oficiais para se aprofundar

- **Documentação e livro de receitas:** **postext.dev/pt-BR/docs** reúne a referência completa de configuração, páginas compostas, CJK/árabe, guias de integração e dezenas de receitas prontas para copiar nos seus projetos.
- **Repositório e downloads:** em **github.com/drnachio/postext** você encontra o código-fonte MIT, os executáveis da linha de comando, as notas de cada versão e os fóruns da comunidade.
- **Presets de amostra:** no painel **Livros** do Sandbox você pode abrir romances clássicos, manuais científicos, revistas, quadrinhos e livros em árabe, chinês e japonês para estudar sua configuração real e reaproveitar técnicas nas suas obras.
- **Guias de migração:** tanto o comando `postext import-idml` quanto a skill `postext-port` trazem exemplos comentados passo a passo para migrar coleções existentes sem perder sua identidade editorial.

Com isso você tem todas as peças para escrever, projetar, revisar e publicar seu primeiro livro com rigor editorial. Abra o Sandbox, importe um rascunho existente ou comece um capítulo em branco e deixe o motor compor sua primeira página dupla completa no instante.

E se o seu objetivo for dar um passo além e incorporar páginas vivas, anotações ou edição direta na sua própria aplicação web ou servidor, a Parte V conduz você passo a passo por toda a API de integração, o visualizador `postext-viewer`, a geometria UTF-16 e a ida a produção com garantias reais de desempenho e segurança.
