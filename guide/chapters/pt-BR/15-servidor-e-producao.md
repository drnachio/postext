# Servidores, pipelines e ida a produção {#servidor-produccion lead="O mesmo motor que compõe páginas no navegador roda sem mudanças no Node, Bun, Deno e pipelines de integração contínua. Antes de levar sua integração a usuários reais, convém dominar a execução no servidor e cinco frentes-chave de produção." summary="Execução em Node com Skia, imagens anotadas, CI/CD, desempenho, memória, CSP e diagnóstico"}

:index{term="integração!servidor e CSP"}Uma integração editorial raramente termina na tela do navegador. Mais cedo ou mais tarde sua plataforma precisará gerar miniaturas com marcas de revisão para envio por e-mail, compilar PDFs noturnos de um catálogo inteiro, barrar um deploy se um capítulo tiver erro de contraste ou servir livros pesados a milhares de leitores em dispositivos com memória limitada.

Neste último capítulo fechamos o círculo técnico: primeiro veremos como rodar o Postext no servidor e em integração contínua com resultados idênticos aos do visualizador web, e depois repassaremos a lista completa de checagem de produção em velocidade, memória, políticas CSP e diagnóstico prático para sistemas reais em produção e alta escala.

## Postext fora do navegador: Node e CLI

Como resume a :ref{id="dev-server-prod"}, você tem dois caminhos complementares para automatizar o Postext no servidor, ambos capazes de reproduzir exatamente as mesmas quebras de linha e fólios do visualizador web:

- **Bibliotecas em Node, Bun ou Deno.** Os pacotes principais (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` e `postext-idml`) rodam no servidor assim que você fornece um canvas compatível (`OffscreenCanvas`). É a opção ideal quando um script consulta comentários no banco para pintar provas anotadas ou exportações sob medida.
- **A linha de comando (`postext`) e seus SDKs.** O binário autônomo embute o motor, todos os exportadores, Skia e fontes padrão. Aceita saída estruturada `--json` e conta com wrappers oficiais para Python (`pip install postext`) e Rust (`cargo add postext`).

### Configurar Node com `@napi-rs/canvas`

Para medir glifos fora do navegador basta registrar `@napi-rs/canvas` (baseado em Skia, o mesmo motor gráfico da CLI) antes do primeiro `buildDocument()`. Cuide de quatro detalhes para que as medidas batam exatamente com o navegador:

1. **Isole as fontes do sistema.** Inicie o processo com `DISABLE_SYSTEM_FONTS_LOAD=1` ativa ao importar o módulo. Assim o Skia medirá apenas com as fontes registradas por `GlobalFonts.register()`, evitando quebras diferentes entre servidores.
2. **Descompacte WOFF2 para SFNT.** O Skia lê TrueType e OpenType; se as fontes de um `.postext` vierem em `.woff2`, descompacte-as antes com `decompressWoff2()` de `postext-pdf`.
3. **Congele recursos OpenType em estilos de algarismos.** Como o Skia não aplica recursos dinamicamente, gere a variante com `freezeFontFeatures()` e registre-a sob seu nome virtual.
4. **Registre imagens e pinte em canvas explícito.** Decodifique cada imagem com `loadImage()`, registre-a via `registerResourceImage()` e pinte no seu canvas com `renderPageToCanvas()`.

:::callout{type="syntax" title="Arranque no Node com Skia"}
```js
import {
  createCanvas, Path2D, DOMMatrix,
  ImageData,
} from '@napi-rs/canvas';

const mk = (w, h) => createCanvas(
  Math.max(1, Math.ceil(w)),
  Math.max(1, Math.ceil(h)),
);
globalThis.OffscreenCanvas = class {
  constructor(w, h) { return mk(w, h); }
};
Object.assign(globalThis, {
  Path2D, DOMMatrix, ImageData,
});
```
:::

### Imagens anotadas, relatórios e validação em CI/CD

Carregado o livro no Node, gerar provas anotadas segue o mesmo fluxo do navegador: resolva as âncoras com `resolveAnchor()`, gere as formas via `layoutAnnotations()`, desenhe a página com `renderPageToCanvas()` e pinte as marcas com `paintAnnotations()` antes de salvar em PNG. Com folhas limpas em cache, basta aplicar `annotationsSvg()` sobre um relatório HTML ou juntar os PNGs anotados com `pdf-lib` para entregar um PDF de comentários.

Em integração contínua, `postext check --strict --json` atua como porta de qualidade: devolve página e intervalo de cada aviso e falha diante de erros de contraste, estouro ou quadros sobrepostos. Para reunir capítulos paralelos, `postext join` (ou `joinBundleFiles()`) monta um único pacote ordenado.

## Orçamento de desempenho e arquitetura fluida

Os testes automatizados do repositório no Chrome sobre Apple M4 permitem dimensionar sua arquitetura com números reais, resumidos na :ref{id="dev-perf-budgets"}. Um capítulo de vinte e sete páginas repinta uma folha alterada em **1,1 ms** e processa `setDocument()` em **0,7 ms**, enquanto a diagramação completa no worker escala com o tamanho do capítulo (20 ms em 5 páginas; 83–110 ms em 39).

Essas cifras viram cinco regras práticas decisivas em produção:

- **Diagrame só o capítulo ativo.** Envie `continuation` e `outline` do livro para manter fólios e referências sem recompor toda a obra nem rodar passada extra de índice a cada tecla.
- **Mova a composição para um Web Worker.** Use `createLayoutWorker()` com um `tapesKey` estável por capítulo e reutilize a referência de `config` entre renderizações para não repetir sua resolução.
- **Evite animações contínuas durante a digitação.** Um loop `requestAnimationFrame` ou animação CSS constante faz o Chrome reter mensagens do worker até o próximo quadro, quadruplicando a latência do Enter.
- **Atualize o DOM em `layout`, não em `change`.** Alterar nós em `change` consome de 5 a 10 ms por tecla; fazê-lo em `layout` coincide com o quadro de pintura sem custo extra.
- **Habilite WebAssembly na sua CSP.** Sem `'wasm-unsafe-eval'`, Knuth–Plass recua para a versão TypeScript: o resultado visual é idêntico, mas cerca de 15% mais lento.

## Memória controlada em qualquer dispositivo

O visualizador mantém pintadas apenas as páginas visíveis mais `2 * overscan` páginas vizinhas. Cada folha ativa usa dois canvas em resolução física (`devicePixelRatio`) a quatro bytes por pixel: uma página de 800 × 1130 px em tela 2× ocupa cerca de 29 MB, e seis páginas (`overscan: 2`) ficam por volta de 170 MB — crescendo com o quadrado do zoom. Assim, um volume de seiscentas páginas consome o mesmo que um capítulo de seis. Em aparelhos com pouca RAM, adote quatro hábitos:

1. **Ajuste `overscan` e `maxZoom`:** reduzir `overscan` para `1` ou `0` (mesmo em tempo real com `setOptions()`) e limitar `maxZoom` (padrão `8`) evita picos de memória ao ampliar.
2. **Libere as imagens ao fechar.** Ao trocar de livro, limpe o cache compartilhado de imagens (teto de 256 MB) com `clearResourceImages()` ou `unregisterResourceImage()` e revogue cada URL criada com `bundleImageUrl()`.
3. **Destrua instâncias ao sair:** lembre-se de chamar `viewer.destroy()` e `worker.dispose()` ao desmontar a tela.
4. **Proteja servidores com pouca RAM:** para livros muito longos no Node, use a CLI ou processe capítulo a capítulo.

## Segurança, Markdown externo e política CSP

Quando terceiros enviam ou editam capítulos em Markdown, o Postext entrega quatro proteções de fábrica: HTML embutido (`<script>`, `<img onerror>`) é impresso como texto literal sem execução; imagens Markdown por URL remota são ignoradas pois só se pintam recursos registrados por `fileId`; aceitam-se apenas links relativos e esquemas seguros (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), nunca `javascript:`; e `openBundle()` bloqueia caminhos que tentem escapar do ZIP (*path traversal*).

Do seu lado, limite o uso de CPU para entradas externas: valide as propriedades permitidas em objetos `config`, imponha limite ao tamanho dos capítulos, diagrame sempre em um worker e passe um `AbortSignal` em `signal` para cancelar compilações lentas.

Quanto à **política de segurança de conteúdo (CSP)**, o visualizador injeta apenas um `<style>` inicial e define textos acessíveis via `textContent`. Se sua política bloqueia estilos em linha, informe um `nonce` ou desative a injeção (`injectStyles: false`) servindo a folha estática `postext-viewer/styles.css`. A :ref{id="dev-csp-rules"} resume as diretivas necessárias.

## Acessibilidade, versões e diagnóstico rápido

O visualizador nasce pronto para leitores de tela e teclado: anuncia cada fólio e anotação como botão focável na ordem de tabulação, adapta as setas para escrita RTL e vertical e traduz todas as mensagens por meio de `labels`. Sua aplicação completa o conjunto assegurando bom contraste nas cores personalizadas da marca e avisos claros para notas ambíguas ou órfãs.

Quanto a **versões**, `postext` e `postext-viewer` avançam juntos sob versionamento semântico e `migrateConfig()` atualiza ajustes antigos segundo `CONFIG_VERSION`. Se um catálogo publicado precisa preservar sua paginação histórica sem variações ao atualizar dependências, fixe ambas as versões exatas e adicione testes ponta a ponta no Chrome (`e2e/keys.mjs`) à sua integração contínua. Conferir tempos reais e capturas de referência nos seus próprios capítulos evita regressões silenciosas de desempenho ou paginação antes de cada entrega em produção ou atualização maior da biblioteca.

:::callout{type="concept" title="Diagnóstico rápido de falhas comuns"}
- **Visualizador em branco de altura zero:** falta altura explícita no contêiner (ou `min-height: 0` em Flex/Grid).
- **Imagens como quadros cinzas:** faltou `registerResourceImage()` antes de pintar, ou há duas cópias de `postext` no bundle.
- **Quebras diferentes ao recarregar ou no Node:** fontes não carregadas antes de diagramar (`prepareFonts` / `worker.prepareFonts`), ou faltou `DISABLE_SYSTEM_FONTS_LOAD=1`.
- **Âncoras deslocadas após salvar:** o backend alterou quebras de linha ou normalizou Unicode depois de criá-las.
:::

## O Livro de Receitas interativo para desenvolvedores

No portal **postext.dev/pt-BR/cookbook** há uma coleção de receitas curtas executáveis no CodePen pensadas para testar cada peça isoladamente antes de integrá-la ao seu produto: visualizador completo de livros, canvas próprio sem visualizador, seleção traduzida em intervalos UTF-16, marcas de revisão em páginas latinas, RTL e verticais, camadas SVG sobre imagens estáticas, resolução de âncoras após revisão, marcador e caderno de leitura, e edição ao vivo com um ou dois cursores simultâneos.

Cada receita exibe o código completo em JavaScript ou TypeScript sem dependências ocultas, e a referência detalhada de cada opção, método e evento vive em **postext.dev/pt-BR/docs/integration**.

### Seu roteiro para entrar em produção

Antes de liberar sua integração para usuários reais, repasse quatro marcos breves: confirme o uso de uma única instância de `postext` entre sua aplicação e o visualizador, garanta o pré-carregamento das fontes antes de medir tanto no navegador quanto no worker (ou no Node com `DISABLE_SYSTEM_FONTS_LOAD=1`), valide sua política CSP com `nonce` ou CSS estático e meça o consumo real de memória no aparelho mais modesto dos seus leitores.

Com esta quinta parte você completa todo o percurso pelo Postext: do ofício tipográfico e das páginas compostas até sua integração em aplicações web, servidores e pipelines de publicação. Todo o ecossistema — código-fonte, documentação, receitas no CodePen e este próprio guia — vive sob licença aberta MIT em **postext.dev** e **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Projeto Postext · postext.dev · Licença MIT
:::
