# Escriure en Markdown editorial {#markdown lead="Tot aquest llibre està escrit en text pla amb un grapat d'extensions netes i llegibles. S'edita còmodament en qualsevol editor, viu a Git sense friccions i expressa què és cada peça del text, mai en quin mil·límetre cau." summary="Sintaxi bàsica, extensions editorials, cites, requadres, codi i bones pràctiques"}

Abans d'explorar els secrets tipogràfics del motor convé dominar el llenguatge amb què t'hi comuniques: el **Markdown enriquit de Postext**:index{term="Markdown enriquit"}. Si ja has escrit mai un fitxer `README` o notes en Markdown, coneixes més de la meitat del camí. Les extensions que afegeix Postext responen sempre a una mateixa filosofia: incorporar allò que tot llibre real necessita —figures numerades, notes al peu, requadres, índexs, fórmules o exercicis— mantenint el text perfectament llegible fins i tot sense previsualitzar-lo.

La :ref{id="markdown-to-page"} mostra d'un cop d'ull aquesta traducció directa: cada marca senzilla que escrius al fitxer `.md` desperta una regla concreta de la configuració i es transforma automàticament en un element maquetat de la pàgina.

## La base: Markdown clar i net

Per al cos habitual d'un llibre n'hi ha prou amb el repertori clàssic:

- **Títols de sis nivells** (`#` a `######`): reserven el nivell `#` per al títol de cada capítol i `##`, `###` per a les seves seccions. La jerarquia real del text alimenta automàticament l'índex general i les capçaleres vives.
- **Èmfasi en línia:** negreta amb `**doble asterisc**`, cursiva amb `_guió baix_` o `*asterisc*`, èmfasi combinat amb `***triple asterisc***`, codi en línia entre accents greus, superíndex amb `^text^`, subíndex amb `~text~` i ratllat amb `~~text~~`. Si necessites imprimir literalment algun d'aquests símbols (com `\$25`), anteposa una barra invertida (`\*`).
- **Llistes i citacions:** llistes amb pics (`-`) o numerades (`1.`) imbricades fins a cinc nivells fent servir dos espais per nivell, i citacions en bloc amb `>`. Un detall important: les llistes conserven el número amb què comencen i cada element s'escriu en una sola línia.
- **Línies en blanc entre blocs:** separa sempre amb una línia en blanc els paràgrafs de les llistes, els blocs delimitats, les citacions i les directives. Així l'analitzador distingeix sense ambigüitat on acaba cada bloc.

:::callout{type="concept" title="Què NO és Markdown de Postext"}
A diferència de CommonMark o GitHub Flavored Markdown, Postext **no fa servir taules amb barres verticals (`|`), ni HTML incrustat, ni imatges en línia `![](...)`, ni regles `---`**. Les taules i figures són *recursos* reutilitzables amb peu, numeració i col·locació pròpia, citats amb `:ref` o inserits amb `::resource` per compartir-los entre diverses edicions sense tocar el text ni duplicar imatges.
:::

## Extensions editorials: la caixa d'eines completa

Un llibre necessita expressar molt més que paràgrafs i pics. La :ref{id="document-format"} reuneix totes les extensions disponibles en una sola taula de referència, organitzades en quatre famílies fàcils de recordar:

1. :index{term="referències creuades"}**Atributs en títols (`{…}`).** Al final de qualsevol títol pots afegir un identificador per a referències creuades (`{#engine}`), un estil d'obertura (`{style="cover"}`), una entradeta (`{lead="…"}`), un resum per a l'índex (`{summary="…"}`) o indicar `{toc="false"}` si no ha de figurar al sumari.
2. :index{term="salts de pàgina (:::pagebreak)"}:index{term="espai vertical (:::space)"}:index{term="directives de bloc"}**Directives de bloc (`:::nom`).** Una línia independent que executa una acció estructural en aquell punt: `:::toc` genera l'índex general, `:::index` compon l'índex analític, `:::pagebreak` afegeix un salt de pàgina amb paritat opcional, `:::columnbreak` salta de columna i `:::space{lines=2}` obre espai vertical exacte en línies de retícula —no apilis mai línies en blanc extra per crear aire—.
3. :index{term="contenidors delimitats"}**Contenidors delimitats (`:::bloc` … `:::`).** Embolcallen diversos paràgrafs amb un rol editorial propi: `:::callout` obre requadres, `:::part` inicia una portadella i canvia el color de part, `:::paragraphs` canvia l'estil d'un grup de paràgrafs, `:::columns` equilibra diverses columnes, `:::verse` respecta cada vers, `:::exercise` crea activitats i `::::page` defineix una pàgina composta.
4. :index{term="versaletes (:smallcaps)"}**Marques en la línia (`:marca[…]`).** Enriqueixen paraules concretes sense tallar el flux: `:chip[Esc]` dibuixa una tecla, `:chip[actiu]{style="state"}` mostra un estat, `:mark[idea essencial]` ressalta text amb banda de color, `:swatch` insereix una mostra cromàtica :swatch{color="#2b4acb"} en línia, `:smallcaps[Segle XXI]` aplica versaletes autèntiques i `:tab` alinea columnes amb tabuladors. Totes les marques hereten la tipografia i el contrast de la configuració central, de manera que n'hi ha prou de canviar un to a la paleta per actualitzar desenes de mencions a tot el llibre, tant en pantalla com al PDF final d'impremta.

## Citar figures, taules, capítols i bibliografia

Una de les idees més potents de Postext és que **mai no col·loques una figura a mà enmig d'una frase**. Les imatges, diagrames SVG, taules i vídeos es declaren com a *recursos* amb un identificador únic, i al Markdown n'hi ha prou d'esmentar-los amb `:ref{id="…"}`.

El primer cop que apareix `:ref{id="markdown-to-page"}` al capítol, el motor fa dues coses alhora: imprimeix la seva etiqueta numerada (*Figura 3.1*) amb el color de part i programa el recurs perquè floti fins al primer buit lliure posterior a aquella frase. Si el tornes a esmentar dos paràgrafs després, només imprimeix l'etiqueta sense duplicar la imatge. Si un recurs ha d'anar exactament en un punt fix (un ornament o una petita taula sense numerar), fes servir `::resource{id="…"}` en la seva pròpia línia.

:index{term="bibliografia (CSL)"}La mateixa marca `:ref` serveix per a **referències creuades** a qualsevol capítol o secció que porti un identificador com `{#engine}`: `:ref{id="engine"}` imprimeix el seu número i títol, i amb `style="page"` imprimeix el número de pàgina actualitzat automàticament (*vegeu la pàgina 10*). Per a treballs acadèmics, Postext admet a més cites bibliogràfiques a l'estil Pandoc (`[@knuth1984]`), formatades amb CSL i reunides al final mitjançant `:::bibliography`.

## Notes al peu, enllaços en paper, matemàtiques i codi

- **Notes al peu:** escriu `[^id]` al costat de la paraula que anotes i defineix el text més avall al capítol amb `[^id]: Text de la nota.` El motor numera les notes en ordre de lectura i les ancora al peu de la mateixa columna on apareixen.
- :index{term="enllaços amb QR en paper"}**Enllaços pensats per a paper i pantalla:** escriu sempre enllaços estàndard `[text](https://…)`. En HTML i EPUB funcionen com a hipervincles normals; en paper i PDF, la configuració `links.print` els pot convertir automàticament en notes al peu amb l'URL abreujat i un codi QR escanejable, sense embrutar la redacció amb adreces llargues.
- **Matemàtiques en sintaxi LaTeX:** les fórmules en línia van entre signes de dòlar (`$a^2 + b^2 = c^2$`) i les equacions centrades entre dobles signes (`$$…$$`), dibuixades com a vectors nítids en totes les sortides.
- :index{term="codi ressaltat"}**Blocs de codi:** fes servir tres accents greus amb el llenguatge i atributs opcionals de títol, numeració de línies i ressaltat. Res dins del bloc no s'interpreta com a Markdown, així que no cal escapar caràcters; a més, el ressaltat lèxic integrat cobreix més de trenta llenguatges amb contrast WCAG verificat en paper i pantalla:

```js {title="llibre.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'ca',
});
console.log(vdt.pages.length);
```

Els colors de sintaxi, el fons del bloc i els números de línia es configuren una sola vegada a `codeStyle`, de manera que tots els llistats del llibre comparteixen el mateix contrast accessible.

## Cinc hàbits per escriure a favor del motor

Escriure per a un motor editorial requereix canviar un parell de costums heretats dels processadors de text:

1. **No insereixis salts de línia manuals ni espais múltiples** per «arreglar» com cau una frase; deixa que el tallador de paràgrafs i els tabuladors facin la seva feina.
2. **Respecta els nivells de títol en ordre** (`#`, després `##`, després `###`): no saltis de `#` a `####` només perquè t'agradi més una mida petita.
3. **Fes servir `:::space` en lloc d'apilar línies en blanc** quan vulguis una pausa visual deliberada entre escenes o abans d'una signatura.
4. **Afegeix text alternatiu (`altText`) a cada imatge:** millora l'accessibilitat del PDF/UA i de l'EPUB sense esforç extra.
5. **Confia en el tauler Revisió:** si oblides tancar un requadre, escrius un `:ref` inexistent o deixes una nota òrfena, el motor t'assenyalarà la línia exacta abans de publicar.

:::callout{type="try" placement="top"}
Al tauler **Text**, afegeix un bloc `:::callout{type="concept"}` amb una frase teva al final d'aquesta secció, seguit de `:::` en una línia a part. Veuràs aparèixer la targeta amb el seu fons tintat i títol en el color de la part a l'instant.
:::

## Exemple complet: un capítol real de dalt a baix

Per fixar tot allò après, observa com es combinen els blocs més habituals en un capítol breu i perfectament vàlid. Fixa't que hi ha sempre una línia en blanc al voltant de cada bloc i ni una sola coordenada visual escrita a mà:

```markdown {title="01-llum.md"}
# La llum i el color {
  lead="Com percep l'ull l'espectre."
}

L'experiment de :ref{id="prisma"} mostrà
que la llum blanca reuneix colors[^1].

:::callout{type="concept"}
La longitud d'ona es mesura amb $\lambda$.
:::

[^1]: Newton publicà els assajos el 1704.
```

## Errors habituals en començar (i com solucionar-los)

Quan vens d'editors tradicionals de Markdown, hi ha alguns entrebancs freqüents fàcils d'evitar des del primer dia:

- **Enganxar una llista o un bloc sota un paràgraf sense línia en blanc:** l'analitzador l'absorbirà dins del paràgraf anterior. Deixa sempre una línia buida abans i després de cada llista, requadre o fórmula `$$`.
- **Escriure paràgrafs que comencen per un any seguit de punt** (com `1978. Knuth publicà…`): Markdown ho interpreta com una llista numerada. Redacta la frase d'una altra manera o anteposa el caràcter invisible `U+2060`.
- **Usar guionets en lloc de guions llargs per a diàlegs:** un guionet curt seguit d'espai (`- Hola`) crea una llista amb pics; en narrativa catalana fes servir sempre el guió llarg (`—Hola`).
- **Escriure taules amb barres verticals (`|`):** en Postext les taules són recursos estructurats en JSON o editables des del tauler **Recursos**, cosa que permet fusions, estils globals i divisió automàtica entre pàgines.
- **Barrejar diversos capítols en un sol fitxer gegant:** dividir el llibre en un fitxer Markdown per capítol accelera la composició incremental, facilita les revisions amb Git i permet obrir cada capítol amb el seu propi estil o paritat.

:::callout{type="concept" title="Un sol text per a totes les sortides"}
Si mantens el teu Markdown net de trucs visuals —sense salts de línia forçats ni espais manuals—, aquest mateix fitxer produirà sense retocs un llibre imprès impecable, un web llegible al mòbil i un EPUB fluid accessible.
:::

Amb el llenguatge d'escriptura dominat, a la Part II passem a l'ofici tipogràfic clàssic: com el motor esculpeix cada línia, equilibra columnes enfrontades i governa llibres multilingües complexos.
