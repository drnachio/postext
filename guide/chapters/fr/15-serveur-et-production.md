# Serveurs, pipelines et mise en production {#servidor-produccion lead="Le même moteur qui compose des pages dans le navigateur tourne sans changement sous Node, Bun, Deno et en intégration continue. Avant d’ouvrir votre intégration à de vrais utilisateurs, maîtrisez l’exécution serveur et cinq leviers clés de production." summary="Exécution sous Node avec Skia, images annotées, CI/CD, performances, mémoire, CSP et diagnostic"}

:index{term="intégration!serveur et CSP"}Une intégration éditoriale s’arrête rarement à l’écran du navigateur. Tôt ou tard, votre plateforme devra générer des vignettes annotées à envoyer par courriel, compiler chaque nuit les PDF d’un catalogue entier, bloquer une mise en ligne si un chapitre échoue au contrôle de contraste ou servir des ouvrages épais à des milliers de lecteurs sur des appareils modestes en mémoire.

Dans ce dernier chapitre, nous bouclons le tour technique : nous verrons d’abord comment exécuter Postext sur serveur et en intégration continue avec un résultat identique à la visionneuse, puis nous passerons en revue la liste de contrôle de production sur la vitesse, la mémoire, la CSP et le diagnostic rapide.

## Postext hors du navigateur : Node et CLI

Comme le résume :ref{id="dev-server-prod"}, deux voies complémentaires automatisent Postext sur serveur, capables toutes deux de reproduire exactement les mêmes fins de ligne et folios que la visionneuse web :

- **Les bibliothèques sous Node, Bun ou Deno.** Les paquets clés (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` et `postext-idml`) tournent sur serveur dès que vous fournissez un `OffscreenCanvas` compatible. C’est la voie idéale quand un script lit des commentaires en base de données pour peindre des épreuves annotées ou des exports sur mesure.
- **La ligne de commande (`postext`) et ses SDK.** Le binaire autonome embarque moteur, exportateurs, Skia et polices par défaut. Il gère la sortie structurée `--json` et dispose d’enveloppes officielles pour Python (`pip install postext`) et Rust (`cargo add postext`).

### Configurer Node avec `@napi-rs/canvas`

Pour mesurer les glyphes hors navigateur, enregistrez `@napi-rs/canvas` (fondé sur Skia, le moteur graphique de la CLI) avant le premier `buildDocument()`. Soignez quatre points clés afin que les mesures coïncident exactement avec le navigateur :

1. **Isolez les polices système.** Lancez le processus avec `DISABLE_SYSTEM_FONTS_LOAD=1` dès l’import du module. Skia mesurera ainsi exclusivement les polices déclarées par `GlobalFonts.register()`, évitant tout écart d’un serveur à l’autre.
2. **Décompressez le WOFF2 en SFNT.** Skia lit le TrueType et l’OpenType ; si les polices d’un `.postext` sont en `.woff2`, décompressez-les d’abord via `decompressWoff2()` de `postext-pdf`.
3. **Figez les fonctions OpenType des chiffres.** Skia n’appliquant pas ces fonctions dynamiquement, créez la variante avec `freezeFontFeatures()` et enregistrez-la sous son nom virtuel.
4. **Enregistrez les images et peignez sur votre canvas.** Décodez chaque image par `loadImage()`, déclarez-la via `registerResourceImage()` et dessinez sur votre canvas avec `renderPageToCanvas()`.

:::callout{type="syntax" title="Démarrage reproductible sous Node avec Skia" placement="top"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Images annotées, rapports et porte qualité en CI/CD

Une fois le livre chargé sous Node, produire des épreuves annotées reprend le flux du navigateur : résolvez chaque ancre par `resolveAnchor()`, calculez les formes par `layoutAnnotations()`, peignez la page avec `renderPageToCanvas()` et posez les marques via `paintAnnotations()` avant d’écrire le PNG. Si des pages propres sont déjà en cache, superposez `annotationsSvg()` dans un rapport HTML — ou rassemblez les PNG annotés avec `pdf-lib` pour livrer un PDF de relecture.

En intégration continue, `postext check --strict --json` joue le rôle de porte qualité : elle renvoie page et plage de chaque avis et échoue en cas d’erreur de contraste, débordement ou cadres qui se recouvrent. Pour réunir des chapitres travaillés en parallèle, `postext join` (ou `joinBundleFiles()`) assemble une archive ordonnée unique.

## Budget de performance et architecture fluide

Les bancs automatisés du dépôt sous Chrome sur Apple M4 donnent des ordres de grandeur concrets, résumés dans le :ref{id="dev-perf-budgets"}. Sur un chapitre de vingt-sept pages, repeindre une feuille modifiée prend **1,1 ms** et `setDocument()` **0,7 ms**, tandis que la composition complète en worker varie selon la longueur du chapitre (20 ms pour 5 pages ; 83–110 ms pour 39).

Ces chiffres se traduisent en cinq règles d’architecture déterminantes en production :

- **Ne composez que le chapitre actif.** Passez `continuation` et `outline` du livre pour garder folios et renvois sans recomposer tout l’ouvrage ni relancer une passe de sommaire à chaque frappe.
- **Déportez la composition dans un Web Worker.** Utilisez `createLayoutWorker()` avec un `tapesKey` stable par chapitre et réutilisez la même référence `config` entre rendus pour éviter de la résoudre à nouveau et garder les pages intactes en cache.
- **Évitez les animations continues pendant la saisie.** Une boucle `requestAnimationFrame` ou une animation CSS permanente pousse Chrome à différer les messages du worker jusqu’à la trame suivante, quadruplant la latence de la touche Entrée sur les chapitres denses.
- **Actualisez le DOM dans `layout`, pas dans `change`.** Modifier des nœuds sur `change` coûte 5 à 10 ms par touche et retarde l’affichage du caractère ; le faire dans `layout` tombe dans la trame de peinture sans aucun surcoût perceptible pour le rédacteur.
- **Autorisez WebAssembly dans votre CSP.** Sans `'wasm-unsafe-eval'`, Knuth–Plass bascule sur le repli TypeScript : le rendu reste rigoureusement identique au pixel près, mais la composition tourne environ 15 % plus lentement sur les longs chapitres et les livres techniques.

## Mémoire maîtrisée sur tous les appareils

La visionneuse ne garde peintes que les pages visibles plus `2 * overscan` pages voisines. Chaque page active consomme deux canvas à résolution physique (`devicePixelRatio`) à quatre octets par pixel : une page de 800 × 1130 px sur écran 2× pèse environ 29 Mo, et six pages (`overscan: 2`) approchent 170 Mo — croissant avec le carré du zoom. Un volume de six cents pages pèse ainsi autant qu’un chapitre de six. Sur appareil limité en RAM, appliquez quatre réflexes :

1. **Ajustez `overscan` et `maxZoom` :** abaisser `overscan` à `1` ou `0` (même à chaud via `setOptions()`) et borner `maxZoom` (`8` par défaut) évite tout pic mémoire au zoom.
2. **Libérez les images à la fermeture.** En changeant de livre, videz le cache partagé d’images (plafonné à 256 Mo) avec `clearResourceImages()` ou `unregisterResourceImage()` et révoquez chaque URL issue de `bundleImageUrl()`.
3. **Détruisez les instances au démontage :** appelez toujours `viewer.destroy()` et `worker.dispose()` en quittant la vue.
4. **Ménagez les serveurs modestes en RAM :** pour de très gros ouvrages sous Node, privilégiez la CLI ou traitez chapitre par chapitre.

## Sécurité, Markdown externe et politique CSP

Lorsque des tiers téléversent ou éditent du Markdown, Postext offre quatre protections natives : le HTML intégré (`<script>`, `<img onerror>`) s’imprime en texte littéral sans jamais s’exécuter ; les images Markdown par URL distante sont ignorées car seules les ressources enregistrées par `fileId` se peignent ; seuls les liens relatifs et schémas sûrs (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`) sont admis, jamais `javascript:` ; et `openBundle()` bloque toute tentative d’évasion hors du ZIP (*path traversal*).

De votre côté, bornez le temps CPU sur entrées non fiables : validez les clés admises dans `config`, limitez la taille des chapitres, composez toujours dans un worker et transmettez un `AbortSignal` dans `signal` pour annuler les compilations trop longues.

Côté **Content Security Policy (CSP)**, la visionneuse n’injecte qu’un unique `<style>` initial et assigne ses libellés par `textContent`. Si votre politique interdit les styles en ligne, passez votre `nonce` ou désactivez l’injection (`injectStyles: false`) en servant la feuille statique `postext-viewer/styles.css`. Le :ref{id="dev-csp-rules"} résume les directives utiles.

## Accessibilité, versions et diagnostic rapide

La visionneuse est conçue d’origine pour les lecteurs d’écran et le clavier : elle annonce chaque folio et chaque annotation comme bouton focalisable dans l’ordre de tabulation, adapte les flèches au RTL et au vertical et traduit tous ses textes via `labels`. Votre application complète le tableau en assurant le contraste des couleurs de marque et des alertes claires pour les notes ambiguës ou orphelines.

Côté **versions**, `postext` et `postext-viewer` évoluent de pair en versionnage sémantique et `migrateConfig()` met à niveau les réglages anciens selon `CONFIG_VERSION`. Si un catalogue publié doit conserver sa pagination historique à la ligne près, figez les deux versions exactes et ajoutez des tests de bout en bout sous Chrome (`e2e/keys.mjs`) dans votre CI. Contrôler temps réels et captures de référence sur vos propres chapitres prévient toute régression silencieuse de vitesse ou de pagination avant chaque mise en ligne.

:::callout{type="concept" title="Diagnostic rapide des pannes courantes"}
- **Visionneuse blanche de hauteur nulle :** hauteur explicite absente sur le conteneur (ou `min-height: 0` en Flex/Grid).
- **Images remplacées par des carrés gris :** `registerResourceImage()` oublié avant peinture, ou deux copies de `postext` dans le bundle.
- **Coupes différentes au rechargement ou sous Node :** polices non chargées avant mesure (`prepareFonts` / `worker.prepareFonts`), ou `DISABLE_SYSTEM_FONTS_LOAD=1` absent.
- **Ancres décalées après sauvegarde :** le serveur a modifié les fins de ligne ou normalisé l’Unicode après création.
:::

## Le Livre de recettes interactif pour développeurs

Sur **postext.dev/fr/cookbook**, vous trouverez une collection de recettes courtes et exécutables sur CodePen conçues pour tester chaque brique séparément avant de l’intégrer à votre produit : visionneuse complète, canvas autonome sans visionneuse, sélection traduite en plages UTF-16, marques de correction en latin, RTL et vertical, couches SVG sur images fixes, résolution d’ancres après révision, surligneur et carnet de lecture, et édition en direct à un ou deux curseurs simultanés.

Chaque recette livre le code intégral en JavaScript ou TypeScript sans dépendance cachée, et la référence complète des options, méthodes et événements vit sur **postext.dev/fr/docs/integration**.

### Votre feuille de route avant la mise en production

Avant d’ouvrir votre intégration à de vrais utilisateurs, cochez quatre jalons clés : vérifiez que votre application et la visionneuse partagent une unique instance de `postext`, assurez le préchargement des polices avant la mesure dans le navigateur, le worker et Node (`DISABLE_SYSTEM_FONTS_LOAD=1`), validez votre politique CSP avec `nonce` ou CSS statique et mesurez la mémoire réelle sur l’appareil le plus modeste de vos lecteurs.

Avec cette cinquième partie s’achève le tour complet de Postext : du métier typographique et des pages composées jusqu’à l’intégration dans vos applications web, serveurs et chaînes de publication. Tout l’écosystème — code source, documentation, livre de recettes sur CodePen et ce guide lui-même — vit sous licence libre MIT sur **postext.dev** et **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Projet Postext · postext.dev · Licence MIT
:::
