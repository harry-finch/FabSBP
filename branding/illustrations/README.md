# Figure de FabSBP

Concept choisi par l’utilisateur le 29 novembre 2026 : **un portique CNC dont le pointeur déplace la broche**. La figure représente le pilotage de la machine : plateau rainuré, rails, pont et broche avec pince et outil. Elle ne représente pas une télémétrie réelle et n’est pas un modèle coté de la ShopBot.

- Source : [gantry.js](gantry.js), figure Hairline maison, sans couleur d’identité.
- Page autonome : [hairline-gantry.html](hairline-gantry.html), ouvrable depuis le disque ; `?play=1` lance le parcours.
- Emplacement : carte FabSBP dans FabBoard, via `figure = "gantry"` dans `roadmap/projet.toml`.
- Parcours : gauche du plateau, droite, premier plan, puis retour au repos. Le pont et le chariot suivent deux ressorts ; le reste de la machine reste fixe.
- Règles principales : sélection sur le plan fixe du plateau, déplacements bornés, pose de repos composée, ressorts pour le geste continu, solides arrondis et sobres.

Pour reconstruire et contrôler, depuis ce dossier :

```sh
node ../../.agents/skills/hairline-create/look.mjs gantry.js --answer 30,25,3 --edge 95,85,3
```

Les planches PNG de contrôle restent locales et ignorées par Git. Le moteur et la page d’essai viennent de `hairline-create` et restent intacts. Hairline est sous licence MIT, © Lucas Marques ; voir les [sources Hairline](https://github.com/lucasmarkes/hairline).

Contrôle du 29 novembre 2026 : validateur accepté ; huit vues dans le cadre ; lecture au repos et au survol correcte ; console sans erreur ; stabilisation en moins de 1,8 seconde. Les planches de mouvement, les miniatures à 240 px et les deux thèmes ont été examinés. La silhouette reste identifiable par les rails, le pont et la broche ; les pièces restent opaques, les déplacements bornés, les arêtes arrondies, et seule la broche porte l’accent. Les critères propres à une absence de contenu ou à une source SVG ne s’appliquent pas à cette figure du métier. Le parcours reste à juger par l’utilisateur dans la page autonome.

La ligne de commande FabBoard reconnaît `gantry` comme figure du projet. La fenêtre FabBoard accessible pendant la session ne présentait pas FabSBP après actualisation ; le rendu sur la carte réelle reste à confirmer dans A-001.

L’utilisateur a choisi le 29 novembre 2026 de réserver la figure à la carte FabBoard, sans ajouter d’intégration dans la future application à la feuille de route.
