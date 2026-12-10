:::part{number="III" title="Au-delà du texte courant" palette="band=#1f7a6d"}
8. Pages composées : gabarits et cadres
9. Bandes dessinées, partitions et exercices interactifs
:::

# Pages composées : gabarits et cadres {#composed lead="Toutes les pages ne sont pas un fleuve continu de colonnes. Manuels scolaires, fiches techniques, infographies et catalogues s’organisent en cadres précis où chaque élément tient sa place. Postext range la structure dans un gabarit et les mots dans le Markdown." summary="Gabarits de page, cadres nommés, cascade de débordement, doubles pages et cartes"}

Dans les chapitres précédents, nous avons travaillé avec des pages en **flux continu** : vous écrivez des paragraphes et le moteur les répartit de colonne en colonne et de page en page. Pourtant, une vaste part de l’édition procède à l’inverse. Songez à une double page de manuel scolaire, une fiche mémo, une infographie de magazine ou un catalogue produits : on dessine d’abord l’architecture spatiale de la page — bandeau de titre, grille de cartes, colonne latérale de données, carte légendée — avant de verser le contenu dans chaque case.

Postext répond à ce besoin par les **pages composées**:index{term="pages composées"}, tout en respectant la règle d’or du moteur : **aucun mot ne réside dans le gabarit** ; positions, formats et boîtes vivent dans la configuration, tandis que textes, figures et libellés demeurent dans le Markdown de chaque chapitre.

## Gabarits de page, cadres et groupes

:index{term="gabarits de page"}Un **gabarit de page** se déclare sous `pageTemplates` dans la configuration et sert de plan d’architecte à toute une famille de pages (jamais à une page isolée). Comme le montre :ref{id="composed-template-flow"}, un gabarit réunit trois ingrédients :

1. **Des cadres (`frames`) :** rectangles dotés d’un nom sémantique (`title`, `lead`, `card`, `key`), d’une largeur, d’une hauteur minimale ou fixe et d’un style issu des `calloutStyles` du livre. Modifier la bordure ou la police d’une carte dans les styles d’encadré actualise aussitôt toutes les pages utilisant ce gabarit.
2. :index{term="cadres et grilles"}**Des groupes et grilles (`groups`) :** ils empilent les cadres à la verticale, les alignent en rangée ou distribuent une série de cartes dans une **grille (`grid`)** répétable (`repeat`). Si une carte s’allonge parce qu’une traduction prend plus de place, les cadres situés dessous descendent automatiquement sans jamais se chevaucher.
3. **La décoration (`decoration`) :** bandeaux de couleur, filets, aplats géométriques et connecteurs vectoriels tracés une fois que les cadres ont pris leur taille définitive, si bien qu’un filet ou un fond peut s’accrocher au bord inférieur d’un cadre variable et suivre toute traduction ou réécriture ultérieure.

:index{term="héritage de gabarits (extends)"}Les gabarits supportent en outre l’**héritage (`extends`)** et les **variantes** page paire / impaire : quand deux mises en page ne diffèrent que par une colonne ou un fond, la seconde hérite de la première et ne déclare que son écart, ce qui évite toute duplication lors de la maintenance d’un grand manuel ou catalogue.

## Remplir un gabarit depuis le Markdown

Dans le chapitre, une page composée s’ouvre par quatre deux-points (`::::page{template="sheet"}`) et se ferme de même (`::::`). À l’intérieur, chaque bloc `:::frame{slot="…"}` verse son contenu dans le cadre correspondant, gardant le texte propre et éditable sans aucune coordonnée ni style incrusté :

:::callout{type="syntax" title="Anatomie d’une page composée" placement="top"}
```markdown
::::page{template="sheet"}
## Postext en une page

Courte introduction dans le cadre de flux.

:::frame{slot="card" label="Écrire"}
Markdown enrichi et directives.
:::

:::frame{slot="key" label="Raccourcis"}
Touche :chip[Cmd+K] pour chercher.
:::
::::
```
:::

Détail essentiel pour l’accessibilité : l’ordre dans lequel les lecteurs d’écran, le PDF/UA et l’EPUB fluide parcourent la page est l’**ordre des blocs dans le Markdown**, jamais l’ordre géométrique de peinture des boîtes. La lecture numérique préserve donc toujours la logique voulue par l’auteur.

## Ce qui se passe quand le texte ne tient pas

:index{term="cascade de débordement"}Dans la vraie édition — et plus encore lors d’une traduction vers une langue plus longue —, un texte tombe rarement juste du premier coup dans un cadre fermé. Au lieu de tronquer les mots à l’aveugle ou d’écraser la boîte voisine, Postext applique la **cascade en quatre étapes** illustrée par :ref{id="overflow-cascade"} et s’arrête dès la première qui résout l’excédent :

1. **Grandir et pousser :** si la hauteur du cadre est automatique, il s’allonge et repousse proprement les cadres qui en dépendent.
2. **Céder de l’espace flexible :** les cadres déclarés compressibles réduisent marge ou retrait interne pour absorber le surplus.
3. **Ajustement fin (`fit`) :** si le cadre l’autorise, le moteur resserre discrètement le texte ou l’image dans les limites typographiques admises.
4. **Suite et avertissement :** si rien ne suffit, le texte coule automatiquement vers un cadre chaîné ou une page de suite (avec mention automatique *Suite page…*) et consigne l’incident dans **Vérifications** avec un **journal de recomposition** détaillant chaque déplacement effectué.

## Doubles pages, connecteurs et cartes légendées

Les pages composées ne s’arrêtent pas à une feuille isolée :

- :index{term="doubles pages composées"}**Doubles pages composées :** un gabarit peut couvrir deux pages en regard comme une surface continue pour une frise chronologique, une carte panoramique ou une ouverture de magazine, en contrôlant ce qui peut franchir le pli et ce qui doit respecter la gouttière.
- :index{term="connecteurs dynamiques"}**Connecteurs dynamiques (`connectors`) :** traits droits, coudes orthogonaux ou arborescences reliant deux cadres — ou un cadre à un point précis d’une photographie — qui restent arrimés même si le texte fait grandir les boîtes.
- :index{term="cartes légendées"}**Cartes et schémas à légendes vivantes (`:::figure` + `::label`) :** l’illustration est conservée sans texte et chaque toponyme ou pièce anatomique s’écrit dans le Markdown, ancré à des coordonnées normalisées de l’image avec filets de rappel et détection des chevauchements. Traduire une carte entière revient alors à traduire ses lignes `::label`, sans jamais rouvrir aucun logiciel de dessin vectoriel ni dupliquer l’image source.

## Modifier les gabarits visuellement dans le Sandbox

S’il est toujours possible d’écrire un gabarit en code ou par script, le Sandbox offre un **mode Maquette** interactif : activé sur une page composée, il révèle la grille, les marges et les limites de chaque cadre. Vous sélectionnez une boîte, la déplacez ou la redimensionnez à la souris tandis que ses coordonnées s’enregistrent en millimètres, puis vous choisissez d’appliquer la retouche à toutes les pages partageant ce gabarit ou de créer une variante héritée propre à cette page.

La page suivante en offre un exemple réel : elle est composée à l’aide du gabarit `sheet` défini dans la configuration de ce guide et remplie directement par les dernières lignes de ce chapitre.

## Tests de charge (+30 %) et vérification automatique

Sur un projet comptant des dizaines de pages composées — manuel de sciences ou catalogue multilingue —, il convient de vérifier qu’aucun cadre ne se chevauche ni ne déborde lorsqu’un texte s’allonge après révision ou traduction.

L’écosystème Postext automatise cet audit à l’aide de contrôles dédiés intégrés à `postext check` et au script `composed_check.py` :

- :index{term="débordements (frameOverflow)"}**`frameOverflow` et `frameCovered` :** signalent aussitôt tout cadre qui déborde ou qu’une boîte voisine recouvre partiellement, en indiquant au millimètre près le décalage utile.
- **`labelOverlap` et `labelOverflow` :** contrôlent dans chaque langue que les libellés de cartes et schémas ne se superposent pas et ne sortent pas du cadre de l’image.
- :index{term="test de charge (--stress)"}**Ordre de lecture et test de charge (`--stress 1.3`) :** vérifient que le HTML et le PDF balisé suivent strictement l’ordre du Markdown et simulent un allongement de 30 % de tous les textes pour repérer les fragilités avant la traduction.

:::callout{type="try"}
Passez à la page suivante (*Postext en une page*), activez le mode **Maquette** dans l’aperçu du Sandbox et sélectionnez l’une des six cartes. Observez la grille sur 3 colonnes, puis modifiez le texte d’une carte dans le panneau **Texte** pour voir la fiche s’adapter aussitôt.
:::

## Quand choisir le flux continu ou la page composée

Rien n’empêche de mêler les deux approches dans un même livre : gardez le **flux continu** pour les chapitres narratifs, essais et développements longs pouvant se répartir librement entre pages, et réservez les **pages composées** (`::::page`) aux planches d’ouverture, fiches techniques, infographies, cartes légendées ou pages de synthèse scolaire dont la géographie visuelle porte le sens.

Un bon critère pratique consiste à vous demander si le lecteur perdrait en compréhension si deux boîtes se retrouvaient sur deux feuillets séparés. Si oui, un gabarit à cadres et grilles protège cette relation spatiale face aux révisions et traductions plus longues, tout en conservant intacts la typographie, la palette vivante et l’ordre de lecture accessible du reste du livre.

Sur la belle page ci-contre apparaît le résultat concret : le gabarit `sheet` défini dans la configuration de ce guide compose les six cartes et le bandeau inférieur directement à partir du Markdown qui clôt ce chapitre.

::::page{template="sheet"}

## Postext en une page

Un livre Postext naît de deux pièces distinctes : un contenu propre en Markdown enrichi et une maquette déclarative en configuration. Modifiez l’une ou l’autre et toutes les pages, renvois et index se recomposent en une fraction de seconde.

:::frame{slot="card" label="1 · Écrire"}
Rédigez en **Markdown enrichi** dans votre éditeur ou dans le panneau *Texte* du Sandbox.

Utilisez titres sémantiques (`#`, `##`), appels `:ref` pour figures et tableaux, encadrés `:::callout`, notes `[^1]`, formules `$…$`, code, BD `:::strip`, partitions `abc` et exercices `:::exercise`.

Le texte ne déclare aucun millimètre : il n’exprime que du sens.
:::

:::frame{slot="card" label="2 · Maquetter"}
Décrivez l’esthétique du livre dans la **configuration** ou dans les panneaux de *Maquette*.

Réglez format, marges en miroir, grille de ligne de base, colonnes, polices, tons directs, lettrines, pages de partie, encadrés et gabarits de pages composées.

Enregistrez tout style en maquette réutilisable pour toute une collection.
:::

:::frame{slot="card" label="3 · Composer"}
Le moteur analyse le texte, mesure sur **canvas sans toucher au DOM** (300–600× plus vite) et coupe les paragraphes entiers en WebAssembly avec **Knuth–Plass**.

Sept passes en boucle équilibrent les colonnes, évitent orphelines, veuves et lignes creuses, placent les flottants après leur appel et bâtissent l’**Arbre de Document Virtuel (VDT)**.
:::

:::frame{slot="card" label="4 · Vérifier"}
Le panneau **Vérifications** et `postext check` auditent tout le livre au fil de la saisie.

Ils repèrent renvois cassés, contraste insuffisant (WCAG AA/AAA), photos sous 300 ppp, glyphes manquants, cadres qui débordent et texte égaré dans la configuration.

Un clic sur chaque avis mène à la ligne exacte du Markdown.
:::

:::frame{slot="card" label="5 · Publier"}
D’un calcul unique naissent **cinq sorties** toujours synchronisées :

- **Canvas et Folio 3D :** aperçu en direct et livre physique sur papier réel.
- **HTML :** lecture web avec vidéos et exercices interactifs.
- **PDF et PDF/X :** document PDF/UA ou planches CMYK d’imprimerie.
- **EPUB 3 et SCORM :** livre fixe ou fluide et cours sur Moodle.
:::

:::frame{slot="card" label="6 · Automatiser"}
Tout le projet voyage dans une archive ouverte **`.postext`** réunissant chapitres, configuration, ressources et polices.

Compilez avec `postext build --watch`, échangez avec **Word (`.docx`)** et **InDesign (`.idml`)**, embarquez la visionneuse React ou portez des livres par agents IA via **WebMCP** et `postext-port`.
:::

:::frame{slot="key" label="Raccourcis et repères de lecture"}
Toute cette fiche est une **vraie page composée** (`::::page{template="sheet"}`) : son bandeau supérieur, la grille 3×2 et ce bandeau résident dans le gabarit `sheet`, et les mots dans le Markdown du chapitre 8. Dans le Sandbox, utilisez :chip[Cmd+F] / :chip[Ctrl+F] pour chercher, :chip[Cmd+Z] pour annuler et :chip[Échap] pour fermer une boîte.
:::

::::
