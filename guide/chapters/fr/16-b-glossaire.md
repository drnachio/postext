# Glossaire essentiel {style="glossary" summary="Termes clés de la typographie éditoriale et du moteur Postext"}

**Affinité (*affinity*).** Valeur (`upstream` ou `downstream`) précisant à quel bord visuel se rattache un curseur lorsqu’un indice UTF-16 coïncide avec un retour automatique ou une frontière bidirectionnelle.

**Ancre de texte.** Objet JSON (`TextAnchor`) portant la plage UTF-16, le texte exact et jusqu’à 32 caractères de contexte par côté pour retrouver une marque après révision.

**Arbre de Document Virtuel (VDT).** Représentation intermédiaire immuable d’un livre composé, contenant les coordonnées exactes de chaque ligne, glyphe et figure. Toutes les sorties lisent le même VDT.

**Archive `.postext`.** Fichier ZIP ouvert et autonome réunissant `preset.json`, chapitres Markdown par langue, ressources graphiques, polices et textes de couverture (`cover.md`).

**Bandeau d’ouverture.** Bande supérieure déclarative ouvrant chaque chapitre en fond perdu dans la couleur de partie, avec numéro, surtitre, titre et chapeau.

**Boucle de convergence.** Cycle (cinq passes au maximum) au cours duquel Postext place les blocs, détecte les conflits et applique l’ajustement de moindre coût jusqu’à stabiliser la géométrie.

**Burasagari (ponctuation débordante).** Règle typographique japonaise laissant légèrement déborder une virgule ou un point hors de la marge finale afin de garder une densité uniforme.

**Césure (*hyphenation*).** Coupure automatique des mots en fin de ligne selon les règles de la langue afin d’éviter les trous dans le texte justifié.

**Colophon.** Mention éditoriale placée au début ou à la fin d’un livre précisant les caractères employés, les données de fabrication et la licence de l’édition.

**Configuration par couches.** Mécanisme séparant le socle commun du livre (`config`) des rares écarts propres à chaque langue ou écriture (`localized.<langue>.config`) dans une seule archive `.postext`.

**Connecteur dynamique (`connector`).** Trait droit, coude orthogonal ou arbre vectoriel reliant deux cadres sur une page composée et restant arrimé même lorsque le texte change de hauteur.

**Couleur de partie (`band`).** Jeton dynamique redéfini dans chaque `:::part` via `palette` qui teinte pages de partie, bandeaux, intertitres, folios et appels de cette section.

**CSL (*Citation Style Language*).** Standard ouvert employé par `postext-citeproc` pour mettre en forme citations bibliographiques (`[@cle]`) et bibliographies selon des normes telles qu’APA, Chicago ou IEEE.

**Découpe (`diecut`).** Ouverture physique ajourée dans un ou plusieurs feuillets, déclarée dans `dieCuts.shapes` afin que le texte contourne le vide et que le PDF inclue la plaque `CutContour`.

**Dos automatique.** Largeur du dos calculée d’après le nombre réel de pages, l’épaisseur du papier (`folio.paper`) et le façonnage (`production`).

**Emplacement de design.** Composition vectorielle déclarative (boîtes, filets, images et textes à jetons) utilisée pour couvertures, ouvertures, pages de partie et titres courants.

**Épaisseur du papier (main).** Épaisseur physique réelle d’une feuille mesurée en micromètres (µm). Associée au nombre de pages, elle fixe la largeur exacte du dos sur la planche de couverture et dans Folio 3D.

**EPUB 3 (fixe et fluide).** Standard ouvert de livre numérique. En mode *fixe*, il reproduit fidèlement la double page imprimée ; en mode *fluide*, le lecteur règle corps, police et marges sur tout écran.

**Flottant.** Figure, tableau, vidéo ou encadré appelé par `:ref{id="…"}` que le moteur place au premier emplacement libre suivant sa mention, jamais avant la phrase qui le cite.

**Flux continu.** Composition où paragraphes, listes, notes et flottants coulent automatiquement d’une colonne et d’une page à la suivante, par opposition aux pages composées sur gabarit.

**Folio et Folio 3D.** Le *folio* est le numéro imprimé d’une page. **Folio 3D** est aussi la visionneuse tridimensionnelle WebGL2 simulant papier, grammage, reliure, découpes, encres métalliques et éclairage de studio.

**Fond perdu (*bleed*).** Débord extérieur de 3 mm au-delà du format fini permettant aux fonds, bandeaux et photos d’atteindre le bord massicoté sans filet blanc.

**Format fini (*trim*).** Dimensions physiques finales du livre après passage au massicot chez l’imprimeur (210 × 280 mm pour ce guide).

**Furigana (ruby).** Petite glose phonétique placée au-dessus ou à côté d’un idéogramme japonais pour indiquer sa lecture, notée `{kanji|lecture}` dans Postext.

**Gouttière (*gutter*).** Blanc séparant deux colonnes voisines sur une page, ou marge centrale proche du pli dans une double page ouverte.

**Grille de ligne de base.** Rythme vertical commun fondé sur l’interlignage du corps sur lequel s’alignent toutes les lignes de texte entre colonnes et au recto-verso du papier.

**Gris typographique.** Impression visuelle de densité régulière offerte par un bloc de texte bien composé lorsque l’espacement et l’interlignage gardent un rythme constant sans lézardes.

**IDML.** Format ouvert XML d’Adobe InDesign que Postext sait exporter (pour finitions en studio) et analyser lors de la migration d’ouvrages existants.

**Jetons dynamiques.** Balises entre accolades (`{chapterTitle}`, `{pageNumber}`, `{attr.lead}`) qui alimentent couvertures, ouvertures et titres courants depuis le manuscrit.

**Justification.** Largeur utile d’une colonne de texte. Pour une lecture prolongée et reposante, on la maintient idéalement entre 45 et 75 caractères par ligne.

**Kashida.** Allongement calligraphique des liaisons entre lettres arabes permettant de justifier les lignes sans couper les mots ni creuser les espaces.

**Kinsoku.** Ensemble de règles typographiques chinoises et japonaises interdisant d’ouvrir une ligne par un signe fermant ou de la clore par un signe ouvrant.

**Knuth–Plass.** Algorithme de programmation dynamique (en WebAssembly) qui évalue chaque paragraphe en boîtes, colle et pénalités pour obtenir des coupures de lignes régulières.

**Lettrine (*drop cap*).** Initiale ouvrant un chapitre en grand corps sur plusieurs lignes du premier paragraphe (`headings.levels[].dropCap`), souvent suivie de quelques mots en petites capitales.

**Marges en miroir (`mirror: true`).** Règle interprétant les marges comme *intérieure* (dos) et *extérieure* (coupe) et les inversant entre page paire et page impaire.

**Mise en page anticipée (*Layout Ahead*).** Voie rapide de l’éditeur (`createPageEditor`) recalculant le paragraphe actif en ~8 ms pendant que le Web Worker recompose le chapitre.

**Mise en page d’édition (`editing: true`).** Mode de `PostextContent` conservant espaces finales pendantes (`hangingSpaces`), espaces initiales et paragraphes ou champs d’exercices vides comme vrais arrêts de curseur.

**OffsetMap.** Carte sérialisable en JSON retournée par `applyEdits()` qui transpose toute position UTF-16 (curseur, sélection ou repère de lecture) vers une révision ultérieure via `mapOffset()`.

**Orpheline, veuve et ligne creuse (*runt*).** Les trois défauts classiques : première ligne isolée en pied, dernière ligne isolée en tête et mot court pendant seul en fin de paragraphe.

**Overscan.** Pages voisines au-dessus et au-dessous de la zone visible que `postext-viewer` garde peintes (deux par défaut) pour défiler avec fluidité à mémoire bornée.

**Page composée.** Page régie par un gabarit (`pageTemplates`) à cadres nommés (`:::frame{slot="…"}`), grilles répétables et connecteurs, où la forme vit dans la configuration et le texte dans le Markdown.

**Parité (verso et recto).** Position d’une page dans un livre ouvert : les pages paires (**verso**) tombent toujours à gauche et les impaires (**recto**) à droite.

**PDF/UA et PDF/X.** Deux normes produites par Postext : **PDF/UA** assure l’accessibilité aux lecteurs d’écran ; **PDF/X** prépare le fichier d’imprimerie avec ICC, CMYK, fond perdu et tons directs.

**Planche (`plate`).** Illustration placée sur une page dédiée (ou en plein fond perdu sans titres courants ni folios) après son appel.

**PostextViewer (`postext-viewer`).** Paquet officiel de visionneuse intégrable virtualisant la peinture canvas par fenêtre glissante, traduisant clics et sélections en plages Markdown et gérant marques, couches et édition.

**Preflight.** Audit automatique avant impression contrôlant résolution des images (300 ppp), espace colorimétrique, noir pur sur texte, fonds perdus et filets fins avant export.

**SCORM.** Standard de modules de cours interactifs compatible avec Moodle, généré depuis le Sandbox à partir de livres munis d’exercices `:::exercise`.

**Surimpression (*overprint*).** Règle de prépresse imprimant une encre (noir du texte ou vernis) par-dessus le fond sans le défoncer, évitant tout halo blanc au repérage.

**TapesKey.** Clé de chapitre dans le worker (`createLayoutWorker`) qui mémorise les mesures par paragraphe et réutilise les pages intactes sans scintillement dans `setDocument()`.

**TextRect.** Fragment géométrique renvoyé par `rangeRects()` par segment continu de ligne, portant sa boîte `rect`, son polygone exact `quad` (rotation ou vertical), sa `baseline` et son `fontSize`.

**Titre courant (*running head*).** Ligne supérieure rappelant le titre du livre sur les pages paires et le chapitre actif sur les pages impaires grâce à des jetons comme `{chapterTitle}`.

**Ton direct (*spot ink*).** Encre indépendante de la quadrichromie CMYK (telle `PANTONE 871 C` dans ce guide) sortant sur sa propre plaque `Separation` dans le PDF/X.

**Vérifications (panneau).** Audit en direct du Sandbox — équivalent à `postext check` — signalant débordements, contrastes insuffisants, images basse résolution ou cadres superposés avec saut au Markdown.

**Vernis sélectif (*varnish*).** Finition d’imprimerie (brillant, satiné ou mat) posée sur une zone ciblée sur sa propre plaque et réagissant à la lumière dans Folio 3D.

**Verovio.** Bibliothèque de gravure musicale vectorielle chargée à la demande dans Postext pour composer des partitions écrites en ABC, MusicXML, MEI ou Humdrum.

**WebMCP.** Interface d’outils du Sandbox permettant à un agent d’intelligence artificielle d’inspecter, corriger et éditer des livres en direct dans le navigateur.

**Zone sûre (`safeArea`).** Rectangle posé sur une photographie ou une case protégeant le sujet principal afin que le moteur rogne les bords sans jamais entamer l’essentiel.
