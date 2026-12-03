---
id: R-017
titre: "M13 — Exécution automatique sans usinage"
resume: "Exécuter en l’air (broche coupée, sans fraise) un fichier .sbp réel validé depuis l’app bureau macOS avec préparation guidée, ETA live, pause, variation d’avance et arrêt propre."
statut: livree
jalon: M13
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Valider pour la première fois l’exécution automatique de bout en bout d’un véritable fichier `.sbp` sur la ShopBot PRS depuis macOS, en toute sécurité (broche physiquement coupée, sans fraise, Z relevé dans l’air), afin de prouver que la file de blocs, la progression, l’ETA, la surcharge d’avance live, la pause, l’abandon et le journal fonctionnent en conditions réelles.

## Inclus

- Déverrouillage explicite de l’autorité `LEVEL 6 — DRY-RUN AUTOMATIC EXECUTION` : toute commande de broche (`C6`/`SO,1,1`) ou de sortie dangereuse dans le `.sbp` est **neutralisée et journalisée comme inhibée (`dry-run`)** — `OUT` reste strictement à `0x00` pendant toute la tâche.
- Parcours complet depuis l’application bureau macOS : chargement d’un `.sbp` (`test-air-m2.sbp` puis un extrait ou fichier atelier exécuté en l’air), vérification profil + préparation guidée (`M9A` : référencement XY, X0/Y0, Z0 haut dans l’air).
- Diffusion complète du plan (linéaires, rapides, arcs `CG`, pauses programmées), suivi live de la trajectoire sur le plateau `600 × 1200 mm`, comparaison durée prévue vs durée réelle et test de la **variation d’avance (`Feed override`)** en direct sur les segments de coupe.
- Vérification réelle des boutons `Pause` (arrêt propre `< 1 s`, remontée `SafeZ`, reprise), `Stop / Abandon` (désarmement propre `C0`/`FB`, sorties `0x00`) et séquence après tâche (dégagement Z + parcage).
- Protocole d’essai `docs/protocol/TEST_PROTOCOL_M13.md` et vérification du journal durable en fin d’exécution.

## Hors périmètre

- Toute activation physique de la broche ou de l’aspiration (`R-019` / `M15`) et tout enlèvement de matière (`R-020` / `M16`).
- Les tests d’incidents provoqués et de reprise après crash / coupure USB (isolés dans `R-018` / `M14`).
- Les scripts OpenSBP personnalisés avancés (maintenus désactivés).

## Dépendances

- `R-016` (`M12.1`), `R-026` (`M12.2`), `R-012` (`M9A`) et `R-010` (`M8`).

## Critères d'acceptation

- En mode `LEVEL 6 (dry-run)`, aucun paquet `0xF0` non nul n’est jamais émis même si le `.sbp` contient `C6` ou `SO,1,1`.
- Un parcours complet en l’air (`test-air-m2.sbp` avec arc `CG` + `PAUSE 2`, puis un job atelier en l’air) s’exécute sans aucune erreur de checksum ni décrochage tampon, avec position finale `ST50` conforme (`±0 pas`) et écart ETA documenté.
- Modifier le `Feed override` en direct module visiblement la vitesse de coupe sans altérer la géométrie ni la vitesse des rapides ; `Pause` puis `Reprendre` reprend exactement à l’endroit arrêté (`±0 pas`).
- Le journal durable contient l’historique complet et se clôt proprement.

## Vérifications de l'utilisateur

- Exécuter à l’atelier (broche `OFF`, sans fraise, Z0 haut dans l’air) `docs/protocol/TEST_PROTOCOL_M13.md` : lancer `test-air-m2.sbp` et un `.sbp` atelier en l’air, tester `Feed override`, `Pause/Reprise` et `Abandon`, puis valider le comportement et la précision finale.
