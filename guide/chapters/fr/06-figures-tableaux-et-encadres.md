# Figures, tableaux, encadrés et notes {#boxes lead="Un livre vivant ne se réduit pas à un fleuve de paragraphes. Autour du texte principal coexistent schémas vectoriels, tableaux courant sur plusieurs pages, encadrés identitaires, marques en ligne, notes de bas de page et index analytique." summary="Flottants, zones sûres, tableaux, vecteurs SVG, encadrés, puces, notes et index"}

Tout ce qui accompagne le texte courant sans être un simple paragraphe — illustrations, photographies, schémas SVG, tableaux de données et vidéos — porte dans Postext le nom de **ressource**. Séparer les ressources du texte Markdown offre un gain immédiat : vous déclarez une seule fois l’image, son texte alternatif, sa légende et sa règle de placement, puis le moteur les numérote et les loge au meilleur emplacement libre.

## Comment flottent les figures (sans jamais perdre le fil)

:index{term="flottants"}Lorsque vous appelez une illustration via `:ref{id="…"}` — comme ici avec :ref{id="float-placement-safezone"} —, le moteur imprime automatiquement l’étiquette numérotée (*Figure 6.1*) et cherche la première place disponible **après** cette mention, dans l’ordre strict que décrit la figure : d’abord le pied de la colonne courante, ensuite la tête puis le pied de la colonne suivante et, pour les pièces larges (`span: "page"`), la tête ou le pied de la page suivante.

Quatre principes assurent qu’un flottant n’égare jamais le lecteur :

- **Il n’apparaît jamais avant son appel** et n’est jamais rétréci outre mesure pour entrer de force dans un interstice minuscule.
- **Il respecte l’ordre de sa séquence :** la Figure 6.2 ne passe jamais avant la Figure 6.1, mais un tableau en attente de place ne bloque jamais les figures suivantes.
- **Il ne sort pas de son chapitre :** les ouvertures de chapitre et les pages de partie forment des barrières strictes.
- **Il reste calé sur la grille de ligne de base :** bandeaux supérieurs comme légendes en pied restent en registre exact avec le texte voisin, de sorte qu’aucune illustration ne rompt l’alignement des colonnes.

:index{term="habillage de contour"}:index{term="zone sûre (safeArea)"}:index{term="planches (plate)"}Les champs de placement sont résumés dans le :ref{id="placement-options"}. Outre le placement flottant, une photo peut devenir une **planche** (`plate: true` ou `plate: "bleed"` en plein fond perdu sans titres courants ni folios), faire courir le texte autour de sa boîte ou de sa silhouette détourée (`wrap: "contour"`), et définir une **zone sûre** (`safeArea`) : un rectangle protégé autorisant le moteur à rogner quelques millimètres de ciel ou de bord pour équilibrer la colonne sans jamais entamer le sujet principal.

## Vecteurs nets, tableaux coupés et vidéos avec QR code

:index{term="figures vectorielles SVG"}Les schémas **SVG** sont tracés en vecteurs natifs dans Canvas, HTML et PDF : courbes de Bézier, filets fins, transparences et masques de découpe restent d’une netteté infinie au zoom dans le PDF, comme le démontrent :ref{id="vector-rosette"}, :ref{id="vector-chart"} et :ref{id="vector-clip"}. Mieux encore : le texte d’un SVG demeure du vrai texte à polices incorporées, sélectionnable et indexable dans le PDF, et traduisible dans chaque langue du livre sans rouvrir de logiciel de dessin. Pour une impression monochrome, une option convertit tous les schémas en nuances d’une encre unique selon leur luminance.

:index{term="tableaux!en-tête répété"}:index{term="tableaux coupés"}Les **tableaux** sont des ressources structurées dotées d’en-têtes répétables, de cellules fusionnées, d’alignements et de styles globaux. Si un tableau excède la hauteur de la page, Postext le scinde automatiquement entre deux pages en répétant les lignes d’en-tête, en ajoutant *(suite)* à la légende, en signalant la poursuite au pied et sans jamais couper à travers des cellules fusionnées.

:index{term="vidéos avec QR code"}Les **vidéos** agissent comme une ressource à part entière dotée de sa numérotation (*Vidéo 1.1*). En HTML, en EPUB et sur la page même de Folio 3D, elles se lisent directement ; à l’impression PDF, Postext compose l’image d’aperçu munie d’un bouton de lecture et d’un QR code ouvrant la vidéo depuis le papier.

## Encadrés, imbrication et marques dans la ligne

Pour mettre en relief définitions, avertissements, exercices ou apartés, Postext fournit `:::callout{type="…"}`:index{term="encadrés"}. La configuration définit des styles réutilisables — ce guide emploie *Essayez*, *Idée clé*, *Dans le Markdown*, *Note technique*, *Citation en exergue*, *Aparté* et *En chiffres* — en réglant fond, filet, bande, coins, typographie et placement fixe ou flottant.

:index{term="encadrés!imbriqués"}Un encadré peut même **s’imbriquer dans un autre** pour combiner deux niveaux de discours — par exemple une manipulation pratique dans une note technique — ou contenir des colonnes équilibrées grâce à `:::columns` :

:::callout{type="note" title="Deux encadrés dans un même bloc"}
Cet encadré extérieur est une *Note technique* dotée de `keepTogether: true` : il voyage donc avec l’encadré intérieur comme un bloc indivisible.

:::callout{type="try"}
Dans le panneau **Texte**, repérez ce bloc et supprimez la ligne `:::` fermant l’encadré intérieur. Le panneau **Vérifications** signale aussitôt le bloc ouvert.
:::

Après l’encadré intérieur, l’encadré extérieur reprend son style d’origine sans rupture.
:::

Lorsqu’une remarque ne doit pas couper le fil du récit, il suffit d’ajouter `placement="bottom"` ou `"top"` pour la faire flotter comme une figure en bord de colonne, exactement comme l’encadré au filet doré placé ci-dessous.

:index{term="encadrés!flottants"}:::callout{type="aside" placement="bottom" title="Encadré flottant à marqueur"}
Ce style *Aparté* remplace le fond teinté par une fine colonne portant un point et un filet doré vertical (`marker`), et flotte en pied de colonne sans couper la phrase qui le précède.
:::

:index{term="puces et pastilles (:chip)"}Au fil d’une phrase, vous disposez aussi de microcomposants éditoriaux : `:chip[Échap]` dessine une touche :chip[Échap], `:chip[actif]{style="state"}` affiche un état :chip[actif]{style="state"}, `:mark[mot-clé]` applique un :mark[surlignage discret] et `:swatch{color="#1f7a6d"}` insère une pastille de couleur :swatch{color="#1f7a6d"} directement dans la ligne.

## Notes de bas de page et index analytique automatique

Les **notes de bas de page**:index{term="notes de bas de page"} s’écrivent `[^id]` juste après le mot annoté[^note-exemple] et se définissent ailleurs dans le chapitre par `[^id]: texte`. Postext les numérote dans l’ordre de lecture — par chapitre, sur tout le livre ou par page —, les dispose sous un filet court en pied de la colonne d’appel et veille à ne jamais séparer appel et note sur deux pages distinctes.[^note-equilibre] Pour les regrouper en fin de chapitre, il suffit de passer `footnotes.placement` à `'chapterEnd'`.

[^note-exemple]: Voici une vraie note en pied de colonne, définie plus bas dans le Markdown et numérotée automatiquement par le moteur.

[^note-equilibre]: Lors de l’équilibrage des colonnes, Postext déduit la hauteur exacte des notes afin que la page termine toujours à niveau.

Enfin, l’**index analytique**:index{term="index analytique"} se nourrit de marques posées là où vous traitez chaque notion : `:index[terme]` affiche le mot et l’enregistre, tandis que `:index{term="PDF!accessible"}` crée une sous-entrée silencieuse sans modifier la phrase. En fin d’ouvrage, `:::index` trie toutes les entrées selon l’ordre alphabétique de la langue, regroupe les plages de pages consécutives et transforme chaque folio en lien cliquable dans le PDF.

## Tableaux avancés et types de ressources sur mesure

Les tableaux Postext vont bien au-delà de simples rangées de texte. Chaque cellule accepte du Markdown en ligne, plusieurs paragraphes, de courtes listes, une couleur de fond propre — pour souligner un total ou un code couleur — voire une petite image ou icône. Le style global `tableStyle` gouverne polices, fond d’en-tête, marges internes et filets (`grid`, `horizontal`, `outer` ou `none`), et l’éditeur du Sandbox transpose lignes et colonnes en un clic.

Outre les trois séquences intégrées (*Figure*, *Tableau* et *Vidéo*), vous pouvez déclarer autant de **types de ressources personnalisés**:index{term="ressources!types personnalisés"} que l’ouvrage l’exige — *Carte*, *Planche*, *Graphique*, *Document* ou *Exemple*. Chacun définit son singulier, son pluriel, son préfixe abrégé (`Cart.`), son modèle de numérotation (`{h1}.{n}` ou continu), son style de légende et son placement par défaut.

## Encadrés à dessin libre et renvois d’index

:index{term="encadrés!à dessin libre"}Lorsqu’un encadré demande un placement graphique précis — fiche de personnage, carte à deux valeurs en regard ou cartel sur un tracé —, son style peut porter son propre **dessin (`design` + `setsContent: true`)**. Les jetons `{boxText}`, `{boxText.1}` et `{boxText.2}` lisent alors chaque paragraphe du bloc `:::callout` et le peignent à sa place exacte sans jamais déplacer un mot du Markdown vers la configuration.

Pour guider le lecteur dans un gros volume, combinez les marques d’index avec des attributs avancés : `main` met en gras le folio de définition, `range="start"` et `range="end"` marquent un passage couvrant plusieurs pages (par exemple *28–31*), et `see` ou `seealso` produisent automatiquement les renvois (*voir aussi…*). L’index grandit ainsi au rythme exact du manuscrit.

:::callout{type="concept" title="Une seule source pour notes, légendes et index"}
Rien ne se désynchronise quand vous remaniez un chapitre : déplacer une section du chapitre 6 au chapitre 3 renumérote les figures, transfère les notes et recalcule chaque entrée d’index dans la même passe.
:::

## Légendes, crédits, texte alternatif et masters PDF

La légende d’une figure ou d’un tableau ne se limite pas à une ligne isolée sous la boîte. Dans Postext, `captionStyle` règle l’écart exact avec la ressource, le style du préfixe (*Figure 6.1* en gras et couleur de partie) et la mise en forme de la ligne de **note ou crédit** (`note`), conçue pour mentionner une source de données, l’auteur d’un cliché ou une licence Creative Commons en corps réduit et ton neutre.

:index{term="master PDF (pdfFile)"}Si vous disposez déjà d’un schéma complexe issu d’Adobe Illustrator ou d’un plan technique en PDF vectoriel avec encres CMYK ou polices spéciales, joignez-le à la ressource comme **master d’impression (`pdfFile`)** : l’aperçu web affiche la version légère en SVG ou PNG, tandis que l’export PDF incorpore directement le master vectoriel d’origine sans aucune perte ni pixellisation. Vous profitez ainsi de la souplesse d’une prévisualisation rapide dans le navigateur tout en livrant à l’imprimeur exactement les tracés et séparations préparés par le graphiste.

## Bonnes pratiques pour images et encadrés en production

Pour garder vos chapitres illustrés légers, accessibles et bien équilibrés au fil des révisions :

- **Choisissez la largeur à bon escient :** réservez `span: "page"` aux schémas panoramiques et tableaux larges, et `span: "column"` aux graphiques compacts ou synthèses brèves qui s’intègrent naturellement dans le fil de lecture.
- **Déclarez `width` et `height` sur les images bitmap :** connaître le ratio dès le manifeste permet de réserver la place exacte sans à-coup avant le décodage et d’éviter tout décalage lors du chargement.
- **Évitez de surcharger les encadrés :** un bon encadré éclaire une idée en quatre à huit lignes ; au-delà d’une demi-colonne, pensez à `keepTogether: false` pour autoriser une coupure propre laissant au moins deux lignes de chaque côté.
- **Soignez le texte alternatif dès la rédaction :** rédiger `altText` en même temps que la légende évite une passe d’accessibilité pénible en fin de projet et rend immédiatement vos PDF/UA et EPUB conformes aux lecteurs d’écran.

:::callout{type="try"}
Cliquez sur la légende d’un des trois schémas vectoriels de ce chapitre dans le Canvas du Sandbox, changez son placement de `auto` à `top` dans le panneau **Ressources** et voyez la page se rééquilibrer aussitôt.
:::

Avec figures, tableaux, encadrés, notes et index orchestrés depuis une source unique, l’étape suivante consiste à porter ces règles à l’échelle de livres entiers structurés en parties, dotés de couvertures et publiés en plusieurs langues et écritures sans jamais dupliquer la maquette.
