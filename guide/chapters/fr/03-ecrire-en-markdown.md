# Écrire en Markdown éditorial {#markdown lead="Tout ce livre est rédigé en texte brut avec une poignée d’extensions claires et lisibles. Il s’édite dans n’importe quel éditeur, vit sous Git sans friction et dit ce qu’est chaque élément du texte, jamais sur quel millimètre il tombe." summary="Syntaxe de base, extensions éditoriales, renvois, encadrés, code et bonnes pratiques"}

Avant d’explorer les subtilités typographiques du moteur, il convient de maîtriser le langage qui permet de dialoguer avec lui : le **Markdown enrichi de Postext**:index{term="Markdown enrichi"}. Si vous avez déjà rédigé un fichier `README` ou pris des notes en Markdown, vous connaissez plus de la moitié du chemin. Les extensions ajoutées par Postext obéissent toutes à la même exigence : fournir ce dont tout vrai livre a besoin — figures numérotées, notes de bas de page, encadrés, index, formules ou exercices — tout en gardant le fichier parfaitement lisible même sans aperçu.

La :ref{id="markdown-to-page"} illustre d’un coup d’œil cette traduction directe : chaque marque sobre écrite dans le fichier `.md` active une règle précise de la configuration et se transforme automatiquement en élément mis en page.

## La base : un Markdown clair et sobre

Pour le corps ordinaire d’un ouvrage, le répertoire classique suffit largement :

- **Six niveaux de titres** (`#` à `######`) : réservez le niveau `#` au titre de chaque chapitre et `##`, `###` à ses sections. La hiérarchie réelle du texte alimente automatiquement la table des matières et les titres courants.
- **Emphase dans la ligne :** gras avec `**double astérisque**`, italique avec `_tiret bas_` ou `*astérisque*`, gras italique avec `***triple astérisque***`, code en ligne entre accents graves, exposant avec `^texte^`, indice avec `~texte~` et barré avec `~~texte~~`. Pour afficher littéralement un de ces signes (comme `\$25`), faites-le précéder d’une barre oblique inverse (`\*`).
- **Listes et citations :** listes à puces (`-`) ou numérotées (`1.`) imbriquées jusqu’à cinq niveaux avec deux espaces par retrait, et citations en bloc avec `>`. Détail important : les listes conservent leur numéro de départ et chaque élément s’écrit sur une seule ligne.
- **Lignes blanches entre blocs :** séparez toujours par une ligne vide les paragraphes, listes, blocs délimités, citations et directives. L’analyseur distingue ainsi sans ambiguïté où se termine chaque bloc.

:::callout{type="concept" title="Ce que le Markdown de Postext n’est PAS" placement="top"}
Contrairement à CommonMark ou au GitHub Flavored Markdown, Postext **n’utilise ni tableaux à barres verticales (`|`), ni HTML intégré, ni images en ligne `![](...)`, ni filets `---`**. Tableaux et figures sont des *ressources* réutilisables avec légende, numérotation et placement propres, appelées par `:ref` ou insérées par `::resource` pour être partagées entre éditions sans toucher au texte ni dupliquer les images.
:::

## Extensions éditoriales : la boîte à outils complète

Un livre doit exprimer bien plus que des paragraphes et des puces. Le :ref{id="document-format"} rassemble toutes les extensions disponibles dans un tableau de référence unique, organisées en quatre familles simples à retenir :

1. :index{term="renvois croisés"}**Attributs de titre (`{…}`).** À la fin d’un titre, vous pouvez ajouter un identifiant pour les renvois croisés (`{#engine}`), un style d’ouverture (`{style="cover"}`), un chapeau (`{lead="…"}`), un résumé de sommaire (`{summary="…"}`) ou `{toc="false"}` pour l’exclure de la table des matières.
2. :index{term="sauts de page (:::pagebreak)"}:index{term="espace vertical (:::space)"}:index{term="directives de bloc"}**Directives de bloc (`:::nom`).** Une ligne autonome déclenchant une action structurelle : `:::toc` génère la table des matières, `:::index` compose l’index analytique, `:::pagebreak` insère un saut de page à parité choisie, `:::columnbreak` change de colonne et `:::space{lines=2}` ouvre un blanc vertical calibré en lignes de grille — n’empilez jamais de lignes vides pour aérer.
3. :index{term="conteneurs délimités"}**Conteneurs délimités (`:::bloc` … `:::`).** Ils entourent plusieurs paragraphes dotés d’un rôle éditorial propre : `:::callout` crée un encadré, `:::part` ouvre une page de partie et change la couleur de partie, `:::paragraphs` applique un style de paragraphe, `:::columns` équilibre des colonnes, `:::verse` respecte les vers, `:::exercise` bâtit une activité et `::::page` décrit une page composée.
4. :index{term="petites capitales (:smallcaps)"}**Marques dans la ligne (`:marque[…]`).** Elles enrichissent des mots précis sans rompre le fil : `:chip[Échap]` dessine une touche, `:chip[actif]{style="state"}` affiche un état, `:mark[idée essentielle]` surligne le texte, `:swatch` insère une pastille colorée :swatch{color="#2b4acb"}, `:smallcaps[XXIe siècle]` compose de vraies petites capitales et `:tab` aligne sur taquets de tabulation. Toutes héritent de la palette centrale : changer une teinte actualise aussitôt des dizaines d’occurrences.

## Citer figures, tableaux, chapitres et bibliographie

L’une des idées les plus fécondes de Postext est que **vous ne placez jamais une figure à la main au milieu d’une phrase**. Images, schémas SVG, tableaux et vidéos sont déclarés comme *ressources* portant un identifiant unique, et dans le Markdown il suffit de les appeler avec `:ref{id="…"}`.

La première fois que `:ref{id="markdown-to-page"}` apparaît dans le chapitre, le moteur réalise deux actions à la fois : il imprime l’étiquette numérotée (*Figure 3.1*) dans la couleur de partie et programme la ressource pour qu’elle flotte au premier emplacement libre après cette phrase. Si vous la citez à nouveau plus loin, seule l’étiquette s’imprime sans dupliquer l’image. Si une ressource doit rester à un endroit exact (un ornement ou un petit tableau non numéroté), utilisez `::resource{id="…"}` sur sa propre ligne.

:index{term="bibliographie (CSL)"}La même marque `:ref` gère les **renvois croisés** vers tout chapitre ou section pourvu d’un identifiant tel que `{#engine}` : `:ref{id="engine"}` affiche son numéro et son titre, et `style="page"` imprime son folio mis à jour automatiquement (*voir page 10*). Pour les travaux académiques, Postext accepte aussi les citations bibliographiques de style Pandoc (`[@knuth1984]`), mises en forme via CSL et réunies en fin d’ouvrage avec `:::bibliography`.

## Notes de bas de page, liens sur papier, maths et code

- **Notes de bas de page :** saisissez `[^id]` juste après le mot annoté et définissez la note plus bas dans le chapitre par `[^id]: Texte de la note.` Le moteur les numérote dans l’ordre de lecture et les place au pied de la colonne même où naît l’appel.
- :index{term="liens avec QR code sur papier"}**Liens pensés pour le papier et l’écran :** écrivez des liens standards `[texte](https://…)`. En HTML et en EPUB, ce sont des hyperliens cliquables ; sur papier et en PDF, `links.print` les convertit automatiquement en notes de bas de page contenant l’adresse abrégée et un QR code scannable, sans alourdir votre prose.
- **Mathématiques en syntaxe LaTeX :** les formules dans le texte s’écrivent entre signes dollar (`$a^2 + b^2 = c^2$`) et les équations hors texte entre doubles dollars (`$$…$$`), dessinées en vecteurs nets dans toutes les sorties.
- :index{term="coloration syntaxique"}**Blocs de code :** ouvrez trois accents graves suivis du langage et d’attributs facultatifs de titre, numérotation et surlignage. Rien à l’intérieur n’est interprété comme du Markdown, et la coloration intégrée couvre plus de trente langages avec un contraste WCAG vérifié sur papier comme à l’écran :

```js {title="livre.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'fr',
});
console.log(vdt.pages.length);
```

Les couleurs syntaxiques, le fond du bloc et les numéros de ligne se règlent une seule fois dans `codeStyle`, assurant un contraste homogène à tous les extraits du livre.

## Cinq habitudes pour écrire avec le moteur

Écrire pour un moteur éditorial demande d’abandonner quelques réflexes hérités des traitements de texte :

1. **N’insérez jamais de retours à la ligne forcés ni d’espaces multiples** pour « arranger » la chute d’une phrase ; laissez le coupeur de paragraphes et les tabulations faire leur office.
2. **Respectez l’ordre des niveaux de titres** (`#`, puis `##`, puis `###`) : ne sautez pas de `#` à `####` par simple goût pour un corps plus petit.
3. **Utilisez `:::space` plutôt que d’empiler des lignes vides** pour créer une pause visuelle voulue entre deux scènes ou avant une signature.
4. **Renseignez un texte alternatif (`altText`) sur chaque image** : vous rendez vos PDF/UA et vos EPUB accessibles sans effort supplémentaire.
5. **Faites confiance au panneau Vérifications :** un encadré mal fermé, un `:ref` erroné ou une note orpheline sont signalés à la ligne près avant la publication.

:::callout{type="try" placement="top"}
Dans le panneau **Texte**, ajoutez un bloc `:::callout{type="concept"}` contenant une phrase personnelle à la fin de cette section, suivi de `:::` sur une ligne isolée. La carte apparaît aussitôt avec son fond teinté et son titre dans la couleur de partie.
:::

## Exemple complet : un vrai chapitre de bout en bout

Pour ancrer ces notions, observez comment s’enchaînent les blocs usuels dans un court chapitre parfaitement valide. Notez la présence systématique d’une ligne blanche autour de chaque bloc et l’absence totale de coordonnées visuelles :

```markdown {title="01-lumiere.md"}
# La lumière et la couleur {
  lead="Comment l’œil perçoit le spectre."
}

L’expérience de :ref{id="prisme"} montra
que la lumière blanche réunit plusieurs
couleurs[^1].

:::callout{type="concept"}
La longueur d’onde se note $\lambda$.
:::

[^1]: Newton publia ses travaux en 1704.
```

## Erreurs courantes au démarrage (et comment les éviter)

Quand on vient d’éditeurs Markdown classiques, quelques pièges faciles à prévenir reviennent souvent :

- **Coller une liste ou un bloc sous un paragraphe sans ligne vide :** l’analyseur l’absorbe dans le paragraphe précédent. Laissez toujours une ligne blanche avant et après chaque liste, encadré ou équation `$$`.
- **Commencer un paragraphe par une année suivie d’un point** (comme `1978. Knuth publia…`) : Markdown y voit une liste numérotée. Reformulez la phrase ou insérez devant le caractère invisible `U+2060`.
- **Employer un tiret court pour les dialogues :** un tiret suivi d’une espace (`- Bonjour`) ouvre une liste à puces ; en typographie française, utilisez le tiret cadratin (`— Bonjour`).
- **Taper des tableaux à barres verticales (`|`) :** dans Postext, les tableaux sont des ressources structurées en JSON ou éditables dans le panneau **Ressources**, ce qui autorise les fusions, les styles globaux et les coupures propres entre pages.
- **Tout regrouper dans un seul fichier géant :** découper le livre en un fichier par chapitre accélère la composition incrémentale et clarifie les historiques Git.

:::callout{type="concept" title="Un seul texte pour toutes les sorties"}
En gardant votre Markdown exempt d’artifices visuels — sans sauts de ligne manuels ni espaces de calage —, ce fichier unique produit sans retouche un livre imprimé irréprochable, une lecture web fluide et un EPUB accessible.
:::

Le langage d’écriture maîtrisé, la Partie II ouvre le métier typographique : sculpter chaque ligne, équilibrer les colonnes et orchestrer des éditions multilingues.
