# Comment utiliser ce guide {style="front-double" toc="false"}

Ce manuel explique ce qu’est Postext, comment il fonctionne et comment maîtriser ses outils, du premier chapitre en Markdown jusqu’à l’imprimerie ou la publication web.

:::callout{type="concept" title="Cinq parcours rapides"}
- **Auteurs et docs :** chapitres 1 et 3 (Markdown), 6 (figures, tableaux et notes) et 10 (Sandbox et sorties).
- **Maquettistes :** Partie II complète (chapitres 4 à 7) sur la grille, les colonnes, les palettes et le multilingue.
- **Scolaire, BD et musique :** chapitres 8 et 9 sur les gabarits, le lettrage, les partitions et les exercices.
- **Prépresse et automatisation :** chapitres 11 et 12 sur CMYK, encres métalliques, Folio 3D, CLI, InDesign et IA.
- **Développeurs :** Partie V (chapitres 13 à 15) sur `postext-viewer`, géométrie, ancres, édition, Node et CSP.
:::

## Un livre composé par lui-même

Chaque page que vous avez sous les yeux est composée par le moteur à partir de texte brut et d’une seule configuration : parties en cinq couleurs, lettrines, titres courants, schémas, BD, partition, exercices et index se recalculent à l’instant sans retouche manuelle.

Dans le Sandbox sur [le site officiel de Postext](https://postext.dev), éditez n’importe quelle phrase, changez la palette ou le format pour voir les colonnes se rééquilibrer aussitôt, téléchargez votre archive `.postext` pour Folio 3D ou restaurez l’original en un clic.

:::columnbreak

## À propos de cette édition

**Fabrication et typographie.** Composé en *Fraunces* (titres et lettrines), *Lora* (corps de texte), *Bricolage Grotesque* (intertitres), *Geist* (interface, tableaux et légendes) et *Geist Mono* (code), toutes sous licence libre SIL OFL. Les schémas sont des SVG vectoriels dessinés à échelle unifiée (4 u/mm) au texte net et sélectionnable dans le PDF final.

**Encre spéciale et couverture.** La teinte or est déclarée en ton direct métallique `PANTONE 871 C`, et la couverture physique inclut une réserve de vernis brillant ainsi qu’un dos calculé automatiquement selon l’épaisseur du papier dans Folio 3D.

:::callout{type="try" title="Comment suivre les exemples"}
Vous trouverez des encadrés *Essayez-le dans le Sandbox* proposant de brèves expériences sur ce guide même, et des blocs *Dans le Markdown* donnant la syntaxe exacte de chaque résultat.
:::

## Logiciel libre et communauté

Postext et ce guide sont distribués sous **licence ouverte MIT** pour les projets personnels, les maisons d’édition commerciales ou les plateformes éducatives. Le code source, les binaires de la CLI, le skill `postext-port`, la documentation et les forums résident sur [le dépôt officiel sur GitHub](https://github.com/drnachio/postext), où vous pouvez soumettre des cas typographiques ou partager votre archive `.postext`.
