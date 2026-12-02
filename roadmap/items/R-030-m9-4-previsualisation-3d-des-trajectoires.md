---
id: R-030
titre: "M9.4 — Prévisualisation 3D des trajectoires (bascule 2D/3D et contrôle visuel Z)"
resume: "Ajouter une vue 3D filaire WebGL en complément de la vue 2D pour inspecter les profondeurs Z, SafeZ, le volume du brut et les dépassements hors plateau sans impacter le démon."
statut: livree
jalon: M9
cree: 2026-12-02
maj: 2026-12-02
livree: 2026-12-02
---
## But

Compléter la vue de dessus 2D (`M9.2`) par une prévisualisation 3D filaire fluide afin que l’opérateur voie d’un coup d’œil ce que le 2D masque : les profondeurs de passes Z, les hauteurs de dégagement `SafeZ`, les plongées, les arcs/hélices `CG`, l’alignement du brut par rapport au martyr (`StockTop` vs `Spoilboard`) et tout débordement hors enveloppe avant de lancer la machine.

## Inclus

- Bascule instantanée **`2D / 3D`** dans la zone canevas du poste de conduite, plus raccourcis de caméra rapides (**Dessus 2D**, **Isométrique 3D**, **Face XZ**, **Côté YZ**, **Recadrer**) et orbite/panoramique/zoom souris fluides.
- Rendu 3D filaire GPU léger (WebGL / Three.js dans la WebView UI, strictement isolé de `fabsbp-daemon` selon `ADR-0001`) consommant directement le `ExecutionPlan` compilé (`M5`) :
  - Plateau martyr `600 × 1200 mm` gradué avec origine machine `(0, 0)` et origine travail active (`X0/Y0`) translatée en position réelle.
  - Volume translucide optionnel du brut (épaisseur issue du `.sbp` ou saisie opérateur) positionné correctement selon le mode actif (`Dessus du brut` vs `Plateau / martyr`).
  - Distinction visuelle nette dans les jetons `fab-design-system` (sombre et clair) : coupes exécutées vs coupes restantes, déplacements rapides (`J2`/`J3`) en pointillés discrets, plan `SafeZ`, et **surlignage rouge immédiat** de tout segment sortant du plateau `600 × 1200 mm` ou plongeant sous la tolérance martyr.
  - Cône outil temps réel distinguant visuellement **position mesurée (`ST50`)** vs **position estimée** (jamais ambigu).
- Repli automatique propre vers la vue 2D si WebGL est indisponible ou désactivé, et gestion fluide des gros fichiers `.sbp` (buffer GPU unique sans bloquer l’UI ni le démon).

## Hors périmètre

- Simulation volumique d’enlèvement de matière / copeaux en temps réel (voxels ou booléens de maillage façon VCarve/Fusion).
- Toute modification de la trajectoire ou édition FAO depuis la vue 3D.
- Toute dépendance graphique ou WebGL dans les crates Rust cœur/démon (`fabsbp-core`, `fabsbp-sbp`, `fabsbp-daemon`).

## Dépendances

- `R-024` (`M9.2` poste de conduite et vue 2D) et `R-006` (`M5` `ExecutionPlan` avec bornes XYZ et métadonnées Z).

## Critères d'acceptation

- Basculer entre `2D` et `3D` (ainsi que *Iso*, *Face XZ*, *Côté YZ*) fonctionne instantanément sur `contour-1.sbp`, `tr9.sbp` (`Spoilboard`, 72 arcs `CG`) et `trophee.sbp` (`StockTop`) en thèmes sombre et clair sans erreur console ni avertissement `svelte-check`.
- Changer le mode `StockTop` ↔ `Spoilboard` ou déplacer l’origine travail `X0/Y0` met immédiatement à jour la position 3D du tracé par rapport au plateau/brut et surligne en rouge tout débordement XY ou plongée Z hors limite.
- Un fichier lourd de `50 000` segments reste fluide (`>= 30 fps` à l’orbite sur macOS) et ne perturbe aucune latence IPC avec `fabsbp-daemon`.
- Désactiver ou simuler l’absence de WebGL bascule proprement sur la vue 2D avec un message informatif sans bloquer le poste de conduite.

## Vérifications de l'utilisateur

- Ouvrir `contour-1.sbp`, `tr9.sbp` et `trophee.sbp` dans la vue 3D, tester les vues *Iso / Face XZ / Côté YZ*, provoquer un débordement plateau et une discordance `StockTop`/`Spoilboard`, et confirmer la lisibilité en thème sombre et clair.
