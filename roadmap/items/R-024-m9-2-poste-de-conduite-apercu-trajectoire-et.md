---
id: R-024
titre: "M9.2 — Poste de conduite, aperçu trajectoire et diagnostics"
resume: "Brancher le poste de conduite complet (coordonnées, confiance, aperçu trajectoire réel, ETA, pause/reprise/avance et diagnostics) sur le démon en faux matériel."
statut: livree
jalon: M9
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Donner à l’opérateur un poste de conduite bureau complet et réellement branché au démon (`M8`), où chaque fichier `.sbp` chargé depuis le disque s’affiche fidèlement à l’échelle du plateau `600 × 1200 mm` avec ses vraies durées (`M7`), ses coordonnées temps réel, son niveau de confiance par axe, ses commandes de pause/intervention/reprise (`M6`) et ses panneaux de diagnostic à divulgation progressive.

## Inclus

- Chargement natif de n’importe quel fichier `.sbp` depuis le disque via dialogue système Tauri, compilation par `fabsbp-sbp` côté démon et affichage de la vraie géométrie **positionnée sur le plateau `600 × 1200 mm` à l’endroit réel de l’origine travail active** (segments linéaires, rapides, arcs `CG`, bornes XYZ, origine machine XY vs origine travail, distinction visuelle stricte *position mesurée* vs *estimée* et *trajet exécuté* vs *restant*, et **mise en évidence rouge immédiate de tout dépassement hors plateau** avec blocage du bouton Lancer).
- État vide soigné avec la figure Hairline `gantry` avant chargement d’un fichier.
- Affichage live synchronisé au démon des coordonnées machine et travail (`tabular-nums`), de la confiance physique par axe (`XY` et `Z`), du type de surface Z (`Dessus du brut` vs `Plateau / martyr` avec verrouillage sur discordance), de la barre de progression et de l’ETA issus de `JobTimeline` / `RuntimeEtaSnapshot` (`M7`).
- Câblage réel sur le faux contrôleur des panneaux : **Aller aux coordonnées (`GoToCoordinates`)**, **Zéros manuels séparés (`X0`/`Y0`/`Z0`)**, **Pause / Hold**, **Intervention manuelle en pause avec verrou de ré-entrée**, **Surcharge d’avance (`Feed override`)**, **Aspiration manuelle** et **Reprise guidée (`RecoveryPlan` `M6`)**.
- Tiroir ou onglet *Diagnostics / Expert* à divulgation progressive : vue live des entrées/sorties (`IN1`–`IN4`, `OUT1`/`OUT4`), profondeur du tampon circulaire (`8` emplacements), journal durable et infobulles métier explicites.

## Hors périmètre

- Aucune commande de mouvement réel sur la machine (exécution exclusivement sur `FakeV2xxController` en `M9.2`).
- L’assistant de création de profil (`R-025`) et les séquences de préparation guidée pas-à-pas (`R-012`).

## Dépendances

- `R-011` (`M9.1`), `R-010` (`M8`), `R-007` (`M6`) et `R-008` (`M7`).

## Critères d'acceptation

- Charger `contour-1.sbp`, `tr9.sbp` ou `trophee.sbp` depuis le disque affiche le tracé exact dans le plateau `600 × 1200 mm`, détecte automatiquement la référence Z déclarée (`StockTop` vs `Spoilboard`) et affiche la durée estimée identique à `fabsbp sbp inspect`.
- Pendant une simulation complète sur `FakeV2xxController`, l’avancement suit le plan d’exécution (jamais les lignes `.sbp`), une variation d’avance met à jour uniquement l’ETA ajustée (en gardant la durée prévue intacte), et un jog en pause verrouille la reprise directe jusqu’à validation de la ré-entrée.
- Un crash simulé ou une panne injectée affiche le `RecoveryPlan` réel issu de `fabsbp-journal` avec ses cases obligatoires.
- Contraste WCAG AA vérifié en thèmes sombre et clair, `npm run check` sans avertissement a11y, et `cargo test --workspace` vert.

## Vérifications de l'utilisateur

- Ouvrir les 3 fichiers `.sbp` réels de l’atelier dans l’app bureau, lancer une tâche simulée complète (avec variation d’avance, pause + jog manuel + ré-entrée, puis panne injectée + reprise guidée) et juger la clarté visuelle et cognitive du poste de conduite.
