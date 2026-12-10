:::part{number="V" title="Intégration et développement" palette="band=#4a3b7c"}
13. Intégrer Postext dans votre application
14. Géométrie, ancres, marques et édition sur page
15. Serveurs, pipelines et mise en production
:::

# Intégrer Postext dans votre application {#integracion lead="Postext n’est pas seulement un éditeur visuel ni un outil en terminal : c’est un noyau modulaire en TypeScript conçu pour intégrer de vraies pages de livre dans des CMS éditoriaux, liseuses, plateformes pédagogiques et chaînes de publication." summary="Modèle Markdown et UTF-16, paquets et points d’entrée, chargement, Web Workers et postext-viewer"}

:index{term="intégration!architecture et visionneuse"}Jusqu’ici, nous avons utilisé Postext en tant qu’auteurs, maquettistes ou opérateurs prépresse. Mais bien des équipes bâtissent leurs propres produits au-dessus du moteur : un CMS où auteurs et correcteurs relisent des épreuves en direct, une bibliothèque numérique où chaque lecteur surligne des passages et garde ses notes d’une édition à l’autre, ou un portail éducatif composant des manuels interactifs depuis sa base de données.

Cette cinquième partie s’adresse aux développeurs de ces systèmes. Au fil des trois derniers chapitres, nous verrons comment s’articulent les paquets officiels, comment charger livres, ressources et polices sans figer l’interface, comment traduire tout clic en position exacte dans le texte et comment passer en production avec de solides garanties de vitesse, mémoire et sécurité dès la mise en ligne, sans surprise à l’échelle.

## Deux familles de produits et une frontière nette

Même si les applications bâties sur Postext sont très variées, la plupart se rattachent à l’un de ces deux scénarios :

- **Systèmes éditoriaux et de révision.** Un CMS ou outil de correction où plusieurs rôles rédigent, commentent et valident des livres. L’équipe a besoin d’apercevoir les vraies pages, de sélectionner une phrase pour poser une remarque ou proposer un remplacement et de retrouver ce fil après réécriture du chapitre.
- **Applications de lecture et d’étude.** Une liseuse, un portail pédagogique ou une bibliothèque présentant des ouvrages publiés. Les lecteurs alternent entre page simple et double page, surlignent en couleur, tiennent un carnet de notes latéral et reprennent leur lecture au point exact.

Ces deux usages partagent exactement les mêmes paquets parce que l’API trace une frontière de responsabilités limpide, résumée par :ref{id="dev-integration-arch"}. **Postext prend en charge la composition typographique, la géométrie et le dessin ; votre système garde la maîtrise totale du métier.**

Vous ne trouverez ni utilisateurs, ni permissions, ni statuts de validation ni fils de discussion dans aucun paquet officiel. Votre application conserve ses données dans sa propre base et les traduit en quatre primitives comprises par le moteur : une **plage** du Markdown, une **ancre** munie de contexte, une **annotation** visuelle et une **édition** de texte.

:::callout{type="concept" title="Deux règles d’or du modèle d’intégration"}
**1. Le Markdown est votre source de vérité.** Chaque chapitre réside dans votre stockage aux côtés de la configuration, des polices et des ressources. Toute réponse du moteur renvoie toujours à ce texte source.

**2. Les plages sont des indices UTF-16 par chapitre.** Une plage prend la forme `{ start, end }` avec `end` exclu, compté à partir de zéro en incluant le *frontmatter*. Ainsi, `markdown.slice(start, end)` renvoie exactement les mots visés. Stockez toujours l’identifiant du chapitre avec chaque plage.
:::

## Paquets, points d’entrée et installation

Le noyau (`postext`) et la visionneuse (`postext-viewer`) sont publiés en version synchronisée sur npm et sur JSR (`@postext/postext` et `@postext/viewer`). Comme la visionneuse déclare `postext` en dépendance paire (*peer dependency*), installez les deux ensemble afin que votre application partage **une unique instance** du moteur en mémoire.

Ce point est capital : `postext` tient un registre d’images décodées, polices et caches par instance de module. Si votre gestionnaire de paquets duplique le moteur sous deux chemins, la visionneuse ne verra pas les images enregistrées par votre code. Avec npm ou Bun, utilisez les paquets npm ; Deno et pnpm résolvent une seule copie depuis JSR, et sur *esm.sh* ajoutez `?deps=postext@<version>` à l’import de la visionneuse.

Chaque paquet expose plusieurs points d’entrée pour ne charger que l’utile, récapitulés dans le :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Démarrage minimal avec polices et visionneuse" placement="top"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Charger livres, polices et images

:index{term="VDT (arbre de document virtuel)"}Toutes les requêtes de géométrie, marques et rendu partent de l’objet `VDTDocument` retourné par `buildDocument()`. Cette fonction est synchrone et tolérante aux fautes : devant un renvoi cassé ou une police absente, elle applique un repli et consigne l’avis dans `doc.contentWarnings` avec type, page et indices dans le Markdown.

Si vous manipulez des archives `.postext`, le module `postext/bundle` couvre tout le cycle. `openBundle()` ouvre le ZIP, applique `migrateConfig()` s’il vient d’une version antérieure et renvoie chapitres, configuration, ressources, fichiers et langue. Ensuite, `loadBundleFonts()` et `registerBundleImages()` préparent polices et images, et `buildBundle()` compose tous les chapitres à la suite. En sens inverse, `createBundle()` assemble vos données en archive `.postext`.

### Polices prêtes avant la mesure et images

Lors de la composition, Postext mesure chaque mot avec les fontes chargées à cet instant ; si une police télécharge encore, il mesurera avec un repli système et produira des coupes fausses. Utilisez `prepareFonts()` avec un résolveur `resolve` — qui ne charge que familles, graisses et plages `unicode-range` utiles — ou `buildDocumentWithFonts()`, qui prépare les polices puis recompose si une variante manquait. `onFontsChanged()` prévient si une fonte arrive après coup.

Pour les images, leurs dimensions déclarées suffisent à la composition, mais peindre sur canvas impose d’enregistrer chaque fichier via `registerResourceImage()` ou `registerSvgImage()`. Si une image finit de charger après le premier rendu, appelez simplement `viewer.repaint()`.

### Chaîner les chapitres et composer en Web Worker

:index{term="Web Worker"}Sur un gros ouvrage, évitez de recomposer tous les chapitres à chaque modification : composez uniquement le chapitre actif en lui passant l’état `continuation` (pages précédentes, parité et compteurs) ainsi que l’`outline` du livre (titres et sommaire). Il garde ainsi ses vrais folios et renvois sans payer le coût de l’ouvrage entier.

Pour que l’interface ne se fige jamais sur un long chapitre, `postext/worker` propose `createLayoutWorker()`, qui compose hors du fil principal avec deux optimisations clés pour les livres volumineux :

- **Cache par `cacheKey` :** conserve les huit derniers chapitres composés pour rouvrir une section instantanément.
- **Bandes par `tapesKey` :** mémorise les mesures par paragraphe et renvoie les mêmes références d’objets pour les pages intactes, accélérant les repeintures.

N’oubliez pas qu’un Web Worker ne voit pas les polices chargées dans la page principale : transférez-les avec `prepareFonts()` ou `registerFonts()` du worker. Les images n’interviennent qu’au rendu et n’ont jamais besoin d’être envoyées au worker.

:::callout{type="note" title="Ne normalisez jamais le Markdown à la volée" placement="top"}
Tous les indices comptent des unités UTF-16 sur la chaîne exacte remise au moteur, y compris les retours `\r` et les caractères hors plan de base (deux unités). Si votre serveur altère les fins de ligne ou normalise l’Unicode à la sauvegarde, il décale toutes les ancres : normalisez une seule fois à l’import.
:::

## La visionneuse de pages (`postext-viewer`)

:index{term="visionneuse (postext-viewer)"}Le paquet `postext-viewer` monte une vue défilante et accessible dans tout conteneur HTML de hauteur explicite (comme `height: 80vh`, ou `flex: 1; min-height: 0` en Flex ou Grid). Pour qu’un livre de six cents pages consomme autant de mémoire qu’un court chapitre, elle ne peint que les pages visibles plus une marge `overscan` au-dessus et au-dessous (deux par défaut), libérant les canvas hors fenêtre.

Les options courantes se modifient à chaud par `setOptions()` sans recréer la visionneuse : `zoom` (`'fit-width'`, `'fit-page'` ou facteur numérique), `trim: true` (masque fond perdu et traits de coupe tout en gardant les coordonnées), `spread: 'facing'` (doubles pages en regard selon la reliure) et `labels` (libellés accessibles dans votre langue).

À chaque nouvelle composition, `setDocument()` compare le document page par page : les feuillets intacts ne scintillent pas et gardent leurs couches, tandis que les pages modifiées se peignent sur un canvas tampon puis s’échangent sans déplacer le défilement.

### Événements, couches personnalisées et frameworks

En vous abonnant avec `viewer.on()`, vous recevez chaque interaction traduite en plages Markdown. Distinguez bien les deux événements de sélection : `selectionchange` se déclenche pendant le glisser (pratique pour activer des boutons) et `select` une seule fois au relâcher ou au double-clic (idéal pour ouvrir un menu ou formulaire). Avec `controlledSelection: true` ou `preventDefault()` sur `selectionrequest`, vous filtrez librement toute sélection. Les autres événements clés sont `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` et `documentchange`.

Grâce à `addLayer()`, vous superposez sur chaque page vos propres tracés canvas (`paint`) ou nœuds DOM (`mount` et `update`) qui vivent au rythme de la fenêtre peinte. Sous React, `postext-viewer/react` offre `<PostextViewer>`, synchronisant props et événements sans recréer l’instance ; sous Vue, Svelte ou Angular, montez-la sur le nœud DOM et appelez `destroy()` au démontage.

## Applications de lecture et d’étude

Qui développe une liseuse ou une plateforme d’étude assemble ces mêmes briques selon trois schémas directs :

1. **Ajustement aux mots entiers.** Sur `select`, étendez la plage avec `wordRangeAt()` — compatible chinois et japonais — et ignorez les événements `source === 'api'` afin d’éviter toute boucle lors de la mise à jour.
2. **Barre flottante et carnet.** Combinez `rangeRects()` et `pageToClient()` pour placer une palette de couleurs sur le passage, en la repositionnant sur `scroll` et `zoomchange`. Depuis le panneau latéral, `revealAnnotation()` centre chaque note et `pageLabel` fournit le folio imprimé (chiffres romains compris).
3. **Repère de lecture stable.** Sur une édition figée, sauvegardez `scrollPosition` (`pageIndex` et `fraction`). Pour survivre à des rééditions corrigées, associez `caretNear()` à une ancre vide et retrouvez-la via `revealOffset()`.

Si votre produit affiche déjà ses propres pages — ou si vous voulez relier un éditeur, un système de commentaires et un moteur de révision —, le chapitre suivant détaille la géométrie bidirectionnelle, les ancres résistantes, les sept marques éditoriales et l’édition directe sur page.
