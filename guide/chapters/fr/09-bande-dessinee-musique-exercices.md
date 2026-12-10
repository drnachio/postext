# Bandes dessinées, partitions et exercices interactifs {#comics lead="À première vue, une bande dessinée, une partition musicale et un cahier d’exercices semblent loin d’un moteur de texte. Tous trois partagent pourtant la même nature : un contenu structuré en texte brut auquel Postext applique des règles exactes de lettrage, gravure et correction." summary="Bandes et planches de BD, notation musicale avec Verovio, douze exercices et SCORM"}

:index{term="Verovio (partitions)"}L’un des traits qui distinguent Postext de tout autre moteur éditorial est sa capacité à composer des ouvrages mêlant récit et autres langages graphiques : bande dessinée, musique écrite et cahiers pédagogiques interactifs. Dans les trois cas, la discipline du moteur demeure intacte : illustrations et styles vivent dans les ressources et la configuration, tandis que dialogues, notes de musique et questions corrigées résident dans le Markdown du chapitre.

## Bande dessinée : cases, bulles et traduction sans retouche

Dans la fabrication classique d’une bande dessinée, traduire un album oblige à effacer manuellement le texte incrusté dans les planches et à relettrer chaque bulle dans un logiciel graphique. Postext renverse ce flux:index{term="bande dessinée"} en partant d’**illustrations muettes sans texte**.

:index{term="bandes de BD (:::strip)"}Sur chaque dessin, on déclare une seule fois la zone sûre de recadrage, la position de la bouche de chaque personnage parlant et les visages que les bulles ne doivent jamais masquer. Le scénario s’écrit ensuite dans le chapitre via `:::page` (planche entière) ou `:::strip` (bande flottante dans un article), en découpant la grille par une syntaxe compacte telle que `30 [30 | 20 | *] / *` et en listant chaque réplique sur une ligne (`editor: …`, `sfx: …`).

Le moteur lettre:index{term="lettrage"} toutes les bulles dans un corps uniforme, forme des ovales équilibrés, oriente l’appendice vers la bouche du locuteur, réunit deux répliques consécutives d’un même personnage en bulles bilobées et **ne rétrécit jamais le corps** pour faire entrer un texte trop long. En édition arabe ou japonaise (manga), il inverse automatiquement le sens de lecture de droite à gauche — et lettre même à la verticale — sans retoucher une seule image.

La bande de :ref{id="guide-strip"} a été lettrée en direct lors de la composition de ce chapitre : ses trois dessins sont muets et les dialogues tiennent en trois lignes de Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Bande lettrée automatiquement par Postext. Les trois illustrations muettes sont partagées entre langues ; les bulles et l’onomatopée naissent de trois lignes dans le Markdown de ce chapitre." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: La version allemande déborde d’une ligne page 212 !
::panel{art=strip-screen}
designer: Pas de souci : on ajuste le paragraphe, pas toute la page.
::panel{art=strip-book}
sfx: CLAC !
:::

## Partitions musicales gravées depuis le texte

La **notation musicale**:index{term="notation musicale"} s’écrit directement dans le chapitre au sein de blocs délimités, tout comme un extrait de code. Postext accepte quatre formats standards de la communauté musicale :

- **ABC :** compact, lisible et très rapide à saisir pour mélodies, méthodes et recueils de chansons.
- :index{term="notation musicale!ABC et MusicXML"}**MusicXML :** le format d’échange exporté par MuseScore, Dorico, Sibelius et Finale.
- **MEI :** le standard académique pour les éditions critiques et la musicologie.
- **Humdrum :** très répandu en analyse harmonique et répertoire choral.

Sous le capot, Postext s’appuie sur **Verovio** (le graveur de la Music Encoding Initiative) pour graver la partition à la largeur exacte de la colonne, découper les pièces longues en systèmes qui sautent de colonne ou de page sans jamais couper une portée et exporter chaque note en vecteur pur doté d’un texte alternatif accessible. Ce module ne se charge qu’à la demande si le livre contient des partitions, sans alourdir un roman.

La mélodie ci-dessous provient de six lignes de notation ABC inscrites dans ce fichier même :

```abc {alt="Courte mélodie en sol majeur à trois temps"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Exercices et cahiers : du papier à la classe numérique

:index{term="édition enseignant"}:index{term="corrigés"}Maquetter à la main un manuel rempli d’activités est l’une des tâches les plus propices aux erreurs : tous les blancs doivent garder la même longueur pour ne pas trahir la réponse, les choix doivent respecter la charte, le corrigé final doit concorder avec chaque énoncé et l’édition enseignant doit surimprimer les solutions en couleur.

Dans Postext, chaque activité s’écrit dans un bloc `:::exercise` … `:::`:index{term="exercices"} en un Markdown lisible par tout enseignant. Une liste à cases (`- [ ]` / `- [x]`) crée un choix multiple ; les mots entre doubles crochets (`[[réponse]]`) deviennent des trous au filet calibré ; les flèches (`A -> B`) forment un appariement. Le :ref{id="exercise-types"} résume les **douze types d’exercices** pris en charge, y compris mots mêlés, mots croisés et opérations posées en colonne générés automatiquement.

Les trois blocs suivants sont de vrais exercices sur ce guide. En PDF, ils s’impriment prêts à remplir au crayon ; en HTML et en EPUB, vous pouvez y répondre et vérifier aussitôt votre score :

:::exercise{level=1}
Quel élément se définit toujours dans la configuration de Postext et jamais dans le Markdown d’un chapitre ?

- [ ] Le texte des titres et des paragraphes
- [x] La couleur du bandeau de chaque partie
- [ ] Quelle figure mentionne une phrase
:::

:::exercise{bank level=2}
Complétez les phrases à l’aide de la banque de mots. Deux intrus s’y cachent :

1. Une figure flotte au premier emplacement libre après son [[appel]].
2. L’algorithme Knuth–Plass évalue le paragraphe [[entier]].
3. Une page composée s’appuie sur un [[gabarit]].

::bank[marge | colonne]
:::

:::exercise{level=2}
Associez chaque format de sortie à sa destination naturelle :

- PDF/X -> Imprimerie professionnelle
- EPUB 3 -> Liseuse numérique
- SCORM -> Plateforme pédagogique
:::

## Corrigés, édition enseignant et cours SCORM

:index{term="exercices!indices et corrigés"}Tout exercice corrigible produit son **corrigé** (avec indices `:::hint` et explications `:::solution`). Un seul réglage décide où paraissent les réponses : masquées, sous l’énoncé, en fin de chapitre, dans un chapitre final `:::solutions` ou surimprimées en couleur pour livrer une **édition enseignant** sans dupliquer les fichiers.

En HTML et en EPUB, l’élève répond à l’écran avec correction immédiate et prise en charge des lecteurs d’écran. Pour les plateformes comme **Moodle**, l’export **SCORM**:index{term="SCORM"} empaquette le livre en module de cours standard qui suit pages vues, note et essais tout en gardant la maquette imprimée.

:::callout{type="try"}
Basculez sur l’onglet **HTML** en haut du Sandbox et répondez aux trois exercices de cette page. Cliquez sur *Vérifier* pour voir la correction interactive, puis revenez sur **PDF** pour comparer la version imprimable.
:::

## Comment écrire une bande de BD dans le Markdown

Bien que la bande de :ref{id="guide-strip"} semble sortie d’un atelier de lettrage, son source tient en huit lignes : `split` partage la largeur en trois cases (`* | * | *`), `::panel` relie chaque dessin muet et chaque locuteur pointe son ancre :

```markdown {title="bande-exemple.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: Elle déborde d’une ligne !
::panel{art=strip-screen}
designer: On ajuste le paragraphe.
::panel{art=strip-book}
sfx: CLAC !
:::
```

:index{term="bande dessinée!bulles et types"}Le type de bulle se choisit entre accolades après le locuteur — `maya{whisper}:` pour un chuchotement, `maya{thought}:` pour une pensée, `maya{shout}:` pour un cri ou `caption:` pour un récitatif — sans jamais toucher à la géométrie de la case ni à l’image d’origine.

## Écrire des exercices avec indices et solutions

Un bloc `:::exercise` accepte un niveau (`level=1..3`), des pictogrammes, une banque de mots `::bank[…]` et des blocs facultatifs `:::hint` (indice à l’écran) et `:::solution` (explication du corrigé) :

```markdown {title="exercice-exemple.md"}
:::exercise{level=2}
Complétez : on coupe un bloc [[entier]].

:::hint
Pensez à la méthode de Knuth–Plass.
:::

:::solution
Knuth–Plass évalue toutes les lignes
du paragraphe avant de fixer les coupes.
:::
:::
```

## Publier un manuel scolaire en cours sur Moodle

Pour les équipes pédagogiques et maisons scolaires, passer du papier à la classe virtuelle impose souvent de remonter deux fois le même programme. Avec l’export **SCORM** de Postext, le paquet généré préserve intégralement l’esthétique du livre — polices, schémas vectoriels, formules mathématiques, partitions et pages composées — tout en ajoutant le suivi standard SCORM 1.2 / 2004 : avancement des pages consultées, notation pondérée des exercices, gestion des tentatives et retours accessibles au clavier comme au lecteur d’écran.

:::callout{type="concept" title="Un seul manuscrit, quatre produits éditoriaux"}
D’un unique cahier en Markdown naissent à la fois le **livre imprimé élève**, l’**édition imprimée enseignant** aux corrigés en couleur, l’**EPUB 3 interactif** et le **cours SCORM** pour l’environnement numérique de travail.
:::

## Personnaliser les styles BD, musique et exercices

Chacun de ces trois formats spécialisés hérite de l’identité visuelle de votre ouvrage via son bloc de configuration dédié, sans retoucher les chapitres :

- **En bande dessinée (`comics`) :** police et corps uniques de lettrage (`lettering`), styles de bulles (dialogue, pensée, chuchotement, cri et onomatopée `sfx`), largeur des gouttières intercases et sens artistique (`artDirection: "rtl"` pour le manga).
- **En musique (`scoreStyle`) :** police de gravure musicale (Bravura, Leland ou Petaluma), hauteur de portée en millimètres, numérotation des mesures et espacement entre systèmes.
- **En exercices (`exerciseStyles`) :** pastille numérotée (carrée, arrondie ou ronde dans la couleur de partie), marqueurs de choix multiple (cercles, cases ou lettres), épaisseur des filets à compléter, symboles de niveau et encadré de banque de mots.

Un manuel de langues, une méthode de solfège ou une collection de romans graphiques gardent ainsi la même cohérence esthétique que tout le catalogue, tout en laissant chaque auteur travailler exclusivement sur son texte sans manipuler la mise en page graphique.

## Lecture guidée en EPUB et import de partitions

:index{term="bande dessinée!lecture guidée EPUB"}Lors d’un export BD en EPUB 3 fixe, Postext exploite les coordonnées exactes de chaque case pour générer automatiquement une **lecture guidée (*Guided View*)** : sur téléphone ou petite tablette, le lecteur avance case par case dans l’ordre naturel (occidental ou manga de droite à gauche) sans jamais zoomer ni faire défiler à la main. La même géométrie produit aussi des descriptions structurées accessibles pour chaque réplique.

De la même façon, les partitions issues de MuseScore, Dorico ou Sibelius s’enregistrent comme ressources `score` en MusicXML ou MEI, s’appellent par `:ref{id="…"}` et reçoivent légende numérotée, texte alternatif et saut automatique de systèmes d’une colonne ou d’une page à l’autre. Vous pouvez ainsi réunir dans un même manuel des exemples brefs en ABC saisis directement dans le Markdown et de longues œuvres importées en MusicXML sans aucune rupture de gravure.

Avec les pages composées, la bande dessinée, la musique et les exercices désormais maîtrisés, la Partie IV passe de la mise en page à la fabrication concrète : le Sandbox interactif, les sorties numériques, le prépresse d’imprimerie et l’automatisation.
