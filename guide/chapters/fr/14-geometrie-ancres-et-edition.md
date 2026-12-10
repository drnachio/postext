# Géométrie, ancres, marques et édition sur page {#geometria-edicion lead="Traduire une plage du Markdown en pixels exacts sur la page — et parcourir le chemin inverse depuis un clic ou une frappe — rend possibles le surlignage, le commentaire, la survie des notes après révision et l’écriture directe sur un livre mis en page." summary="API de géométrie, ancres résistantes aux révisions, sept marques éditoriales et édition directe"}

:index{term="intégration!géométrie et ancres"}L’une des idées les plus fécondes de Postext est que le moteur n’oublie jamais d’où vient chaque lettre. Chaque ligne du `VDTDocument` garde son lien exact vers les indices UTF-16 du Markdown d’origine. Grâce à cette mémoire, quatre modules indépendants et composables — géométrie, ancres, marques et édition — transforment des pages figées en surfaces pleinement interactives, aussi bien dans `postext-viewer` que sur votre propre moteur de rendu.

## Traduire entre le Markdown et la page

Les six fonctions majeures de géométrie sont exportées par `postext` et `postext/geometry`. Ce sont des opérations en lecture seule qui ne recomposent jamais le document et appliquent exactement les mêmes calculs que les moteurs Canvas, HTML et PDF. Elles fonctionnent donc sans code spécial sur texte justifié, césures, écriture bidirectionnelle, pages verticales, lettrines, cadres composés pivotés et bulles de bande dessinée, comme l’illustre :ref{id="dev-geometry-anchors"}.

### D’une plage à ses boîtes : `rangeRects` et `caretRect`

La fonction `rangeRects()` retourne un fragment `TextRect` pour chaque segment continu de ligne couvert par la plage, trié par page et dans l’ordre logique de lecture. Si la sélection franchit un saut de page ou mêle arabe et français sur une même ligne, vous ne recevez que les segments visuels réels. Chaque fragment fournit :

- **`rect` :** la boîte englobante alignée sur les axes de la page, suffisante pour les pages horizontales sans rotation.
- **`quad` :** les quatre sommets exacts du polygone suivant l’axe de la ligne. Dessiner ce polygone garantit la justesse en écriture verticale, sur cadres inclinés et dans les bulles pivotées.
- **`baseline` et `fontSize` :** le segment exact de la ligne de base (idéal pour les soulignements) et le corps en pixels de ce segment.

Pour tracer un curseur entre deux caractères, `caretRect()` renvoie un segment `CaretLine` (`from` et `to`) déjà orienté selon le cadre ou l’écriture. À un retour à la ligne automatique — ou sur une frontière bidirectionnelle —, un même indice correspond à deux points visuels : la fin d’une ligne et le début de la suivante. La propriété `affinity` (`'upstream'` ou `'downstream'`) lève cette ambiguïté en précisant de quel côté se colle le curseur. Conserver ce champ avec le décalage évite que le curseur ne saute de ligne au rafraîchissement.

### D’un point sur la page au texte : `caretAt`, `wordAt` et `blockAt`

En sens inverse, trois requêtes répondent à différentes granularités à partir de coordonnées `(x, y)` exprimées en pixels de la page :

- **`caretAt()`** repère la frontière entre caractères la plus proche du clic, avec son `affinity` et son `blockId`. Dans les marges, elle renvoie `null` ; pour obtenir toujours l’arrêt de texte le plus proche même hors colonne, utilisez `caretNear()`.
- **`wordAt()`** étend ce point au mot entier grâce à `Intl.Segmenter` dans la langue du document (chinois et japonais compris), en restant dans le bloc et en écartant les délimiteurs Markdown collés tels que `**` ou `_`.
- **`blockAt()`** retourne la plage complète du paragraphe ou bloc touché, même coupé entre deux colonnes ou deux pages, ce qui est idéal pour commenter un bloc entier.

Ces requêtes respectent aussi les subtilités du métier : un clic sur la moitié gauche ou droite d’une lettrine place le curseur avant ou après, la ponctuation débordante CJK se résout derrière le signe et, sur des cadres superposés, le cadre supérieur l’emporte.

:::callout{type="syntax" title="Surligner le mot cliqué sur un canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Arrêts précis et livres multichapitres

Toutes les requêtes partagent la même définition des arrêts de curseur : elles respectent le *crénage* réel lettre à lettre, couvrent toute la hauteur près d’une lettrine, entrent dans les puces `:chip[…]`, parcourent énoncés et options d’exercices et pivotent dans les bandeaux de titre ou bulles de BD. En revanche, cellules de tableau, gloses *ruby* et numéros automatiques d’exercices ne reçoivent pas de curseur.

Quand une page composée tire du contenu d’un autre chapitre, passez `ownChapter` et `chapter` dans les options pour distinguer à quel fichier Markdown appartient chaque plage. En outre, `postext/geometry` expose des primitives bas niveau comme `moveCaret()` et `blockFrameMatrix()` si vous bâtissez votre propre curseur fléché adapté au vertical ou au droite-à-gauche.

## Des ancres qui survivent aux révisions

Une plage numérique `{ start, end }` ne vaut que tant que personne ne retouche une virgule en amont. Dès que l’auteur ajoute deux lignes au début du chapitre, tous les commentaires suivants se décalent et pointent vers les mauvais mots.

Le module `postext/annotate` règle ce problème avec des fonctions pures opérant sur des chaînes — sans DOM ni canvas, avec un comportement identique dans le navigateur, en worker et sur serveur. Au lieu de stocker des indices nus, enregistrez une **ancre de texte** produite par `textAnchor()`. Cet objet JSON léger stocke la plage d’origine, les mots exacts et jusqu’à 32 caractères de contexte avant et après (`before` et `after`), toujours découpés sans casser de paire de substitution UTF-16. Il accepte aussi les plages vides (`start === end`) pour ancrer un point d’insertion ou un marque-page.

À la réouverture du chapitre après révision externe, appelez `resolveAnchor()`. La recherche procède de façon déterministe du plus strict au plus souple : d’abord la position initiale ; en cas d’échec, le texte avec tout son contexte ; puis elle réduit par moitiés le contexte (16, 8 et 4 caractères par côté) et tente enfin, pour une plage non vide, le texte seul. Elle ne devine jamais en cas d’ex æquo : si plusieurs occurrences existent au palier actif, elle s’arrête et livre jusqu’à 64 candidats. Le :ref{id="dev-anchor-states"} résume les quatre états possibles et la conduite à tenir dans votre flux de révision.

### Appliquer des modifications maîtrisées : `applyEdits` et `mapOffset`

Lorsque votre propre application modifie le texte — par exemple en acceptant des propositions de correction —, inutile de rechercher les autres ancres à l’aveugle. `applyEdits()` applique une liste d’éditions disjointes en une passe et renvoie le nouveau Markdown, toutes les ancres déplacées (avec un drapeau `touched` si une édition a touché leur propre passage) et une carte `OffsetMap` sérialisable en JSON.

Avec cette carte, `mapOffset()` transpose toute autre position externe — curseur d’un collaborateur, sélection active ou repère de lecture — vers la nouvelle révision en choisissant si un point d’insertion reste `'before'` ou `'after'` le texte inséré.

En base de données, le schéma le plus propre stocke une table des révisions de chapitre (`markdown` intact et `edit_map` facultatif) et associe chaque commentaire à un couple chapitre-révision, au JSON de l’ancre et à son statut (`placed`, `touched`, `ambiguous` ou `detached`), préservant ainsi la traçabilité complète des révisions et de leurs auteurs.

## Sept marques éditoriales prêtes à peindre

Une fois vos ancres résolues sur le Markdown courant, il reste à les dessiner sur les pages. `layoutAnnotations()` transforme une liste d’annotations en formes vectorielles prêtes à peindre sur canvas via `paintAnnotations()` ou à superposer en SVG via `annotationsSvg()`, tout en permettant de détecter la marque sous un clic avec `annotationAt()`.

La :ref{id="dev-annotation-marks"} montre le rendu réel des sept types disponibles et le :ref{id="dev-mark-kinds"} détaille leurs champs. Toutes les proportions se calent sur le corps du texte marqué afin d’harmoniser toute taille de police : la biffure traverse le centre optique des bas-de-casse, le soulignement suit la ligne de base (ou le bord droit en vertical) et les teintes par défaut assurent un contraste minimal de 3:1 sur papier blanc comme sur fond sombre.

De plus, `layoutAnnotations()` résout seule les collisions sur chaque page : elle décale les pastilles de remplacement ou d’insertion qui se rencontrent sur une même ligne et empile proprement les fanions de notes en marge (`noteSide: 'nearest'`, `'start'` ou `'end'`) pour qu’ils ne se chevauchent jamais ni ne sortent de la page.

Sur les pages RTL et verticales, les marques suivent automatiquement le flux sans réglage spécial : les fanions passent dans la marge de début ou de fin et les pastilles pivotent avec le cadre. Vous pouvez en outre personnaliser `fontFamily`, `highlightOpacity` (0,35 par défaut), `paper` (pour papier sombre) et `pages` pour cibler certaines feuilles. Ne recalculez `layoutAnnotations()` que lorsque le document ou les marques changent, jamais à chaque image.

Sur votre propre canvas, dessinez la page d’abord puis les marques au-dessus ; en SVG sur des images, chaque marque porte `<g data-annotation="id" data-kind="…">` et `annotationAt()` identifie la marque sous tout clic.

:::callout{type="syntax" title="Calculer et peindre des marques en canvas ou SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'envoyer' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Écrire directement sur la page

:index{term="intégration!édition sur page"}Afficher des pages et les annoter couvre la lecture et la révision, mais bien des CMS éditoriaux veulent aller un cran plus loin : laisser l’auteur cliquer dans une colonne mise en page et taper directement sur le livre comme dans un traitement de texte, en voyant lignes, colonnes, notes et exercices couler à l’instant sans jamais quitter la vue finale.

Postext propose trois points d’entrée selon le stockage de votre application :

1. **Éditeur clé en main :** utilisez `createPageEditor()` ou `<PageEditor>` si vous stockez du Markdown. Un seul appel coordonne visionneuse éditable, worker, historique et prévision anticipée.
2. **Boucle dédiée sur Markdown :** activez `editable: true` avec `applyEdit()` si vous pilotez votre propre worker ou historique.
3. **Modèle propre :** avec un arbre de nœuds ou un document collaboratif, la visionneuse émet des événements `edit` sur le Markdown afin de les traduire en vos propres opérations.

### La mise en page d’édition (`editing: true`)

Composer pour l’imprimerie et composer sous les doigts d’un auteur obéissent à des règles distinctes pour les espaces invisibles. Pour l’impression, Postext supprime les espaces superflues en fin de ligne et écarte les paragraphes vides ; en cours de frappe, appuyer sur Espace ou Entrée doit au contraire faire avancer le curseur et ouvrir une place visible où continuer à écrire.

Activer `editing: true` sur `PostextContent` lève cette tension sans toucher à la maquette : les espaces initiales et internes sont gardées, les espaces finales pendent en bout de ligne (`hangingSpaces`) sans dérégler la justification et les paragraphes ou champs d’exercices vides offrent un vrai arrêt de curseur. À l’export PDF ou EPUB, recomposez sans `editing: true` pour les nettoyer.

### L’éditeur sur page et la mise en page anticipée

Le module `postext-viewer/editor` assemble toutes ces briques dans une saisie fluide (:ref{id="dev-editing-loop"}). À chaque frappe, `applyEdit()` met à jour le Markdown en échappant la syntaxe conflictuelle (`syntax: 'text'`) et `createHistory()` regroupe les rafales en étapes d’annulation.

Pour afficher chaque lettre avant la trame 60 Hz suivante sans attendre le Web Worker, l’éditeur active `ahead: true` (`createLayoutAhead`) : il recalcule localement le paragraphe actif en **8,3 ms médianes** (194 frappes sur 200), tandis que le worker recompose le chapitre entier en arrière-plan et que `setDocument()` échange les pages sans scintiller.

### Pilotage depuis l’interface et sauvegarde sûre

Relier une barre d’outils est immédiat : `apply()` exécute tout `inputType` (gras, italique, lien), `undo()` et `redo()` pilotent l’historique et `onEdit` avec `preventDefault()` verrouille les zones protégées ou validées. Pour les mises à jour externes, appelez `setMarkdown()`, `setConfig()` et `settled()`, sauvegardez le texte dans `change` et n’actualisez votre DOM auxiliaire que dans `layout`. Sous React, `<PageEditor>` s’importe de `postext-viewer/editor/react` (sans embarquer le worker si vous n’utilisez que la visionneuse), et avec un modèle propre `editable: true` livre chaque frappe, collage et composition IME en événement `edit` prêt à synchroniser avec votre état collaboratif.

:::callout{type="syntax" title="Monter l’éditeur complet en un appel" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Ce qu’il faut retenir avant d’activer l’édition directe

Avant d’ouvrir la saisie sur page dans votre application, vérifiez quatre règles simples :

- **Séparez édition et impression :** activez `editing: true` uniquement pendant la saisie pour garder espaces finales et paragraphes vides ; lors de l’export PDF, EPUB ou bon à tirer, composez sans cette option.
- **Ne bloquez pas la trame de frappe :** sauvegardez le Markdown dans l’événement synchrone `change` (avec temporisation vers le serveur), mais actualisez compteurs de pages et panneaux DOM seulement dans `layout`.
- **Réutilisez le worker entre chapitres :** passez votre instance de `createLayoutWorker()` dans l’option `worker` afin de ne pas recharger les polices d’un chapitre à l’autre, et appelez `destroy()` au démontage.
- **Mesurez sur de vrais chapitres :** testez rafales de frappe, Entrée et Retour arrière sur vos chapitres longs pour vérifier que la latence reste sous une trame 60 Hz, en particulier sur des appareils portables modestes.
- **Prévoyez les méthodes de saisie IME :** laissez la visionneuse piloter les événements de composition (`compositionstart` et `compositionend`) afin que les claviers chinois, japonais, coréens ou à touches mortes fonctionnent sans dédoubler aucun caractère.

Avec la géométrie, les ancres, les marques et l’édition interactive résolues dans le navigateur, le dernier chapitre porte le même moteur côté serveur et passe en revue budget mémoire, performances, politiques CSP et sécurité en production. Si vous préférez éviter toute composition côté client, vous y verrez aussi comment automatiser épreuves annotées, exports PDF/X ou EPUB et portes qualité dans votre chaîne d’intégration continue depuis Node ou la ligne de commande, avec exactement la même fidélité typographique.
