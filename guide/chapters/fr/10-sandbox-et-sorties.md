:::part{number="IV" title="De l’écran à l’imprimerie" palette="band=#c0452f"}
10. Le Sandbox et les sorties numériques
11. Prépresse, finitions et livre en 3D
12. Flux professionnels, automatisation et communauté
:::

# Le Sandbox et les sorties numériques {#output lead="Le Sandbox réunit dans une même fenêtre le manuscrit, la maquette et six aperçus en direct. De ce même arbre géométrique naissent les sorties numériques de Postext : Canvas interactif, HTML accessible, PDF balisé avec formulaires et EPUB 3." summary="Interface du Sandbox, les six vues, Canvas, HTML, PDF/UA et EPUB 3"}

Même si Postext est un moteur programmable intégrable à toute application ou exécutable sur serveur, la façon la plus immédiate de le découvrir et de maquetter un livre reste le **Sandbox**:index{term="Sandbox"} sur **postext.dev**. Sans installation ni compte utilisateur, le moteur tourne entièrement dans votre navigateur, vos projets restent stockés localement sur votre poste et chaque retouche se reflète aussitôt sur la vraie page.

Dans cette quatrième partie, nous passons de la composition pure à la livraison. Nous commençons par explorer l’atelier interactif du Sandbox et les quatre sorties numériques issues du même arbre virtuel — Canvas, HTML accessible, PDF/UA à formulaires et EPUB 3 fixe ou fluide — avant d’aborder le prépresse d’imprimerie.

## Visite guidée du Sandbox

Comme le montre :ref{id="sandbox-ui"}, l’interface s’articule autour de trois zones synchronisées en permanence :

- **La barre d’activité (à gauche) :** rassemble sept panneaux spécialisés — **Livres** (gestion des projets, exemples intégrés et import `.postext`, `.docx` et `.idml`), **Chapitres** (plan et réorganisation), **Texte** (éditeur Markdown avec barre d’outils, recherche globale et historique par chapitre), **Maquette** (plus de cinq cents réglages classés et filtrables), **Ressources** (figures, tableaux, zones sûres et polices), **Vérifications** (audit permanent avec saut direct vers chaque avis) et **Exporter** (téléchargement des sorties et liens de partage).
- **L’éditeur synchronisé (au centre-gauche) :** colore la syntaxe Postext, indique le chapitre ouvert et mémorise le curseur dans chaque fichier. Un clic sur n’importe quelle ligne de l’aperçu place aussitôt le curseur de l’éditeur sur cette phrase exacte.
- **La visionneuse à six onglets (à droite) :** permet de basculer en un clic entre **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** et **SCORM** sans quitter le chapitre en cours.

Le Sandbox propose aussi deux modes complémentaires sur l’aperçu : le mode **Contenu** (modifier mots, chiffres et renvois) et le mode **Maquette** (cliquer directement sur un titre, un titre courant, un encadré ou un cadre de page composée pour ouvrir ses réglages ou ajuster sa géométrie en millimètres). Il fonctionne aussi sur mobile et tablette via des panneaux coulissants pour relire un brouillon n’importe où.

:::callout{type="concept" title="Un composant intégrable dans votre propre site" placement="top"}
:index{term="postext-sandbox (React)"}Le Sandbox n’est pas une application fermée : publié sous forme de paquet React `postext-sandbox`, il permet à toute plateforme éditoriale, portail éducatif ou CMS d’embarquer l’éditeur complet avec ses propres styles, langues et modèles sans dépendre de serveurs externes.
:::

## Quatre sorties numériques issues d’un seul arbre (VDT)

Le grand casse-tête de l’édition multicanal consiste à garder synchronisées la version imprimée, l’édition web et le livre numérique. Dans Postext, ce problème disparaît parce que tous les moteurs de rendu lisent le même Arbre de Document Virtuel (VDT), comme le synthétise le :ref{id="output-targets"}.

### Canvas : édition instantanée en direct

:index{term="Canvas (moteur de rendu)"}Le moteur de rendu **Canvas** dessine chaque page directement sur le canevas du navigateur d’après les coordonnées exactes du VDT. Il offre un zoom jusqu’à 400 %, l’affichage en doubles pages en regard, la grille de ligne de base en surimpression, les traits de coupe et l’aperçu des encres spéciales. C’est ce même moteur qui nourrit les textures nettes de Folio 3D et produit des images JPEG ou PNG par script.

### HTML : lecture web sans friction

:index{term="HTML (moteur de rendu)"}Le moteur de rendu **HTML** traduit le VDT en balisage sémantique propre — isolé dans un *Shadow DOM* lorsqu’il est embarqué dans une application — avec deux modes de lecture : **vue fidèle à la page** (reproduisant colonnes et mise en page) et **lecture fluide adaptable** (idéale sur téléphone, avec réglage du corps et mode clair ou sombre). En HTML, les vidéos se lisent sur place, les liens restent cliquables sans QR code et les exercices se corrigent en direct.

### PDF accessible (PDF/UA) et formulaires interactifs

Le paquet `postext-pdf` construit le fichier **PDF** directement à partir des métriques du VDT — sans jamais passer par l’impression PDF du navigateur. Cela garantit la maîtrise totale des polices incorporées (avec sous-ensembles WOFF2/TrueType/OpenType pour des fichiers légers), des vecteurs SVG natifs, des liens internes du sommaire, des signets de navigation et d’une précision submillimétrique.

De plus, tout PDF produit par Postext naît **accessible par défaut (PDF/UA-1)**:index{term="PDF!accessible (PDF/UA)"} : il intègre un arbre complet de balises structurelles (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), le vrai ordre de lecture, la langue du document, les textes alternatifs des images et formules, et marque titres courants et points de conduite comme artefacts pour ne jamais couper la lecture vocale.

Quand l’ouvrage est une fiche administrative, un examen ou un questionnaire, les puces munies d’un attribut `field` deviennent des **champs remplissables natifs du PDF** (texte, nombres, cases à cocher, listes déroulantes et champs calculés qui additionnent ou font la moyenne automatiquement), composés dans la police et le style mêmes du livre.

### EPUB 3 : mise en page fixe et livre fluide

Le paquet `postext-epub` exporte des fichiers **EPUB 3**:index{term="EPUB 3"} conformes et vérifiés selon deux modalités complémentaires comparées par :ref{id="epub-renditions"} :

- :index{term="EPUB 3!mise en page fixe"}**Mise en page fixe (*Fixed Layout*) :** conserve chaque page, colonne, figure, double page et lettrage BD tels qu’ils sortent sur papier. C’est le choix naturel des manuels illustrés, manuels scolaires à pages composées, revues, albums jeunesse et bandes dessinées (avec lecture guidée case par case sur petit écran).
- :index{term="EPUB 3!livre fluide"}**Livre fluide (*Reflowable*) :** réorganise la structure sémantique pour laisser le lecteur choisir corps, police, marges et mode nuit sur toute liseuse à encre électronique, tout en préservant notes contextuelles, tableaux, formules mathématiques, sommaire interactif et exercices corrigibles en direct.

:::callout{type="try"}
En haut du Sandbox, cliquez sur **EPUB 3** pour parcourir ce guide en alternant entre *Mise en page fixe* et *Fluide*. Ouvrez ensuite **Exporter** pour voir que chaque sortie — y compris l’archive ouverte `.postext` — se télécharge en un clic.
:::

## Formulaires interactifs et champs calculés dans le PDF

:index{term="formulaires PDF"}Dans les manuels techniques, carnets de laboratoire, fiches administratives ou sujets d’examen, un document imprimé requiert souvent des champs saisissables sur ordinateur. Avec Postext, nul besoin d’ouvrir Acrobat après coup pour tracer des cases à la main : toute marque `:chip` dotée d’un attribut `field` devient un champ AcroForm natif du PDF.

```markdown {title="formulaire.md"}
Nom : :chip[ ]{field="nom"}
Quantité : :chip[0]{field="qte"}
Prix : :chip[12]{field="prix"}
Total : :chip[0]{calc="qte*prix"}
```

Les champs prennent en charge texte libre, nombres, cases à cocher, menus et formules automatiques (`sum`, `avg`, `min`, `max` ou expressions arithmétiques) recalculés à la volée dans Acrobat, Firefox et la plupart des visionneuses modernes, avec la police et la palette du livre.

## Une accessibilité réelle sans travail additionnel

:index{term="accessibilité (EAA)"}Répondre à l’acte européen sur l’accessibilité (EAA) et à la norme **PDF/UA-1** exige souvent des heures de balisage manuel après l’export depuis des outils classiques. Dans Postext, l’accessibilité découle directement du modèle sémantique :

- Chaque niveau de titre produit sa balise `H1`–`H6` et son entrée dans l’arborescence des signets PDF.
- Listes, tableaux à en-têtes, notes de bas de page, citations et figures reçoivent leurs balises structurelles et leur texte alternatif (`altText`).
- Formules mathématiques et partitions portent une description lisible, tandis que titres courants répétés, folios et points de conduite du sommaire sont marqués comme artefacts pour préserver la fluidité de la lecture vocale.

Ainsi, chaque export PDF/UA ou EPUB 3 répond naturellement aux exigences des bibliothèques publiques, des établissements scolaires et des plateformes réglementées, sans retraitement manuel après chaque révision du manuscrit.

## Embarquer le Sandbox ou la visionneuse dans votre appli

Si vous développez une plateforme web — CMS éditorial, portail documentaire ou environnement pédagogique —, vous intégrez aussi bien la visionneuse légère (`postext-viewer`) que l’éditeur complet (`postext-sandbox`) via un seul composant React :

```tsx {title="Editeur.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function EditeurLivre() {
  return (
    <PostextSandbox
      locale="fr"
      initialMarkdown={chapitre}
    />
  );
}
```

Le composant s’exécute intégralement dans le navigateur de l’utilisateur, respecte la langue choisie et accepte vos propres modèles maison, bibliothèques de polices et gestionnaires de sauvegarde vers votre serveur.

## Partager des épreuves et générer des images par script

Outre l’intégration du Sandbox complet, l’écosystème fournit des outils légers pour les usages web quotidiens :

- **Permaliens et projets partagés :** le Sandbox ouvre directement un modèle dans une langue précise via l’URL (`#preset=mon-livre&lang=fr`), ce qui permet à un éditeur d’envoyer une épreuve relisable par courriel en un seul lien.
- **Images de pages par script :** tout environnement Node, Bun ou Deno peut rendre couvertures, vignettes de catalogue ou doubles pages d’aperçu en JPEG ou PNG à la résolution voulue via `postext images` ou `renderPage()` sur canvas côté serveur.

:::callout{type="concept" title="Même géométrie à l’écran, sur serveur et à l’atelier"}
La visionneuse web, le script serveur et l’exportateur d’imprimerie consomment exactement le même VDT : une couverture générée sur serveur coïncide au pixel près avec la page 1 du PDF final.
:::

## Validation avant publication sur les librairies numériques

Les archives produites par `postext epub` incluent manifeste OPF 3.0, navigation XHTML, métadonnées d’accessibilité et polices incorporées conformes pour passer **EPUBCheck** du premier coup sur les librairies et bibliothèques numériques. Avant de livrer l’édition finale, ouvrez l’EPUB sur au moins deux appareils différents (tablette et liseuse) et vérifiez dans **Vérifications** que chaque figure possède son texte alternatif et un contraste suffisant.

Les sorties numériques étant maîtrisées depuis un seul calcul, le chapitre suivant aborde le passage au papier physique : prépresse PDF/X, encres métalliques, découpes, couvertures à dos automatique et simulation photoréaliste dans Folio 3D.
