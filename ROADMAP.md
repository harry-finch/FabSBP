<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

Cadrage : `FABSBP_MASTER_PROMPT_v1.2.md`, adopté par l’utilisateur le 29 novembre 2026 et affiné dans `roadmap/` en **26 éléments actifs sur 21 jalons** (`M0` à `M17`, avec porte d’arbitrage V2xx en `M4.2`, maquette interactive UX/UI validée en `M7B` avant le moteur `M8`, dé-risquage matériel supervisé `M10`–`M11` depuis macOS avant l’intégration bureau `M9`–`M9A`, séparation de sécurité entre zéros manuels et palpage Z motorisé en `M12`, et retrait de l’interopérabilité FAO externe).

Aucun jalon n’est déclaré livré ; chaque élément est spécifié et validé par vagues avant développement, sans jamais inventer les faits du protocole V2xx. La mise d’équerre documentaire ne vaut ni achèvement de `M0` ni autorisation matérielle. Chaque passage de jalon exige l’accord explicite prévu par le prompt.

**Avancement : 1 livrés sur 26** (4 %)

## Restant à faire

1. **[R-002 M1 — Recherche statique, matériel et corpus OpenSBP atelier](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)** · En cours · jalon M1
   Identifier le contrôleur, le poste Windows SB3 et l’énumération USB macOS, et collecter un corpus réel de fichiers .sbp et configurations sans envoyer de commande.
2. **[R-022 M3.1 — Socle du workspace Rust et isolation cœur/démon](roadmap/items/R-022-m3-1-socle-du-workspace-rust-et-isolation-coeur.md)** · À tester · jalon M3
   Initialiser l’espace de travail Cargo multi-crates sans couplage UI et trancher l’isolation processus démon/interface.
3. **[R-009 M7A — Profils machine et contrats de préparation](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md)** · À tester · jalon M7A
   Définir hors ligne MachineProfile et les exigences de préparation, avec séparation des origines XY et de la référence Z.
4. **[R-006 M5 — Lecture OpenSBP et plan d’exécution](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md)** · À tester · jalon M5
   Transformer hors ligne des fichiers OpenSBP représentatifs en plans d’exécution déterministes et inspectables.
5. **[R-003 M2 — Observation passive des communications](roadmap/items/R-003-m2-observation-passive-des-communications.md)** · Spécifiée · jalon M2
   Observer les échanges entre SB3 et le contrôleur ; SB3 reste l’émetteur et l’utilisateur commande la machine.
6. **[R-004 M3.2 — Rejeu du protocole et faux contrôleur](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md)** · Idée · jalon M3
   Créer le lecteur de captures, les jeux d’essai et un contrôleur V2xx simulé déterministe pour tester le pilote sans machine.
7. **[R-005 M4.1 — Connexion réelle en lecture seule](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md)** · Idée · jalon M4
   Connecter FabSBP depuis macOS uniquement pour des requêtes dont l’innocuité et le caractère de lecture seule sont prouvés.
8. **[R-023 M4.2 — Porte de viabilité V2xx et arbitrage d’architecture](roadmap/items/R-023-m4-2-porte-de-viabilite-v2xx-et-arbitrage-d.md)** · Spécifiée · jalon M4
   Évaluer sur preuves la faisabilité du contrôle direct V2xx (issues A/B/C/D) et le transport USB macOS avant de développer le moteur complet.
9. **[R-007 M6 — Journal durable et modèle de reprise](roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md)** · Idée · jalon M6
   Construire hors ligne le journal, les points de reprise et la reconstruction de l’état logique avant toute exécution de mouvement.
10. **[R-008 M7 — Estimation du temps et chronologie](roadmap/items/R-008-m7-estimation-du-temps-et-chronologie.md)** · Idée · jalon M7
   Calculer hors ligne les durées et la progression à partir du plan d’exécution.
11. **[R-027 M7B — Maquette interactive UX/UI et validation des parcours](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md)** · Spécifiée · jalon M7B
   Choisir la disposition parmi 2 variantes puis valider dans le navigateur une maquette Svelte 5 interactive des parcours clés avant de coder M8 et M9.
12. **[R-010 M8 — Moteur d’exécution et harnais CLI sur faux matériel](roadmap/items/R-010-m8-moteur-d-execution-sur-faux-materiel.md)** · Idée · jalon M8
   Tester le cycle complet d’exécution et le harnais CLI supervisé sur le contrôleur simulé en consommant les contrats de profil et de préparation.
13. **[R-014 M10 — Premiers essais réels sans mouvement via CLI supervisé](roadmap/items/R-014-m10-premiers-essais-reels-sans-mouvement.md)** · Idée · jalon M10
   Exécuter depuis macOS, via le harnais CLI supervisé, uniquement les interactions sans mouvement dont le protocole et la sécurité sont établis.
14. **[R-015 M11 — Premier mouvement d’axe contraint via CLI supervisé](roadmap/items/R-015-m11-premier-mouvement-d-axe-contraint.md)** · Idée · jalon M11
   Réaliser depuis macOS le premier mouvement FabSBP minime et lent sur un axe, selon un protocole approuvé et supervisé.
15. **[R-011 M9.1 — Socle Tauri/Svelte 5, démon isolé et système de design Fab](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md)** · Idée · jalon M9
   Intégrer dans Tauri v2 la maquette Svelte 5 validée en M7B et remplacer le simulateur d’états par la liaison IPC vers le démon isolé.
16. **[R-024 M9.2 — Poste de conduite, aperçu trajectoire et diagnostics](roadmap/items/R-024-m9-2-poste-de-conduite-apercu-trajectoire-et.md)** · Idée · jalon M9
   Afficher coordonnées, confiance, aperçu outil/origines, progression et panneaux pause/reprise/avance sur faux matériel.
17. **[R-025 M9.3 — Assistant initial et inspecteur de profil machine](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md)** · Idée · jalon M9
   Guider la création initiale d’un MachineProfile et fournir son inspecteur compact ainsi que le résumé de préparation.
18. **[R-012 M9A — Préparation guidée et séquences avant et après tâche](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md)** · Idée · jalon M9A
   Exécuter sur faux matériel les actions structurées de préparation et de fin de tâche issues du profil.
19. **[R-016 M12.1 — Déplacements manuels et pose manuelle des zéros XY/Z](roadmap/items/R-016-m12-deplacements-manuels-et-fondations-des-zeros.md)** · Idée · jalon M12
   Ajouter le jogging manuel borné en vitesse, l’arrêt contrôlé et l’établissement explicite manuel de l’origine XY et de la référence Z.
20. **[R-026 M12.2 — Référencement machine et palpage Z motorisé](roadmap/items/R-026-m12-2-referencement-machine-et-palpage-z.md)** · Idée · jalon M12
   Qualifier séparément les fins de course et la platine Z, puis implémenter le référencement et le palpage Z supervisés.
21. **[R-017 M13 — Exécution automatique sans usinage](roadmap/items/R-017-m13-execution-automatique-sans-usinage.md)** · Idée · jalon M13
   Exécuter un petit plan validé sans broche ni coupe, avec profil et préparation contrôlés.
22. **[R-018 M14 — Validation de la reprise sans usinage](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md)** · Idée · jalon M14
   Éprouver reprise rapide et récupération guidée par des interruptions maîtrisées sans coupe.
23. **[R-019 M15 — Intégration de la broche et des sorties](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md)** · Idée · jalon M15
   Intégrer les sorties dangereuses après validation de l’exécution des mouvements et sous supervision.
24. **[R-020 M16 — Premier usinage sur matériau sacrifiable](roadmap/items/R-020-m16-premier-usinage-sur-materiau-sacrifiable.md)** · Idée · jalon M16
   Réaliser une petite coupe supervisée avec outil et fichier connus et paramètres prudents.
25. **[R-021 M17 — Campagne de validation pour l’atelier](roadmap/items/R-021-m17-campagne-de-validation-pour-l-atelier.md)** · Idée · jalon M17
   Définir puis exécuter une campagne représentative avec critères d’acceptation et risques résiduels documentés.

## Actions à faire

- [ ] [A-005](roadmap/actions/A-005-fournir-les-releves-atelier-m1-shopbot-windows.md) Fournir les relevés atelier M1 (ShopBot, Windows SB3, USB macOS et fichiers .sbp) (fournir, R-002)
- [ ] [A-006](roadmap/actions/A-006-valider-le-decoupage-des-crates-cargo-et-adr.md) Valider le découpage des crates Cargo et ADR-0001 (isolation démon/UI) (valider, R-022)
- [ ] [A-007](roadmap/actions/A-007-relire-le-profil-temoin-shopbot-prs-atelier-toml.md) Relire le profil témoin shopbot-prs-atelier.toml et les règles d'invalidation (valider, R-009)
- [ ] [A-008](roadmap/actions/A-008-tester-fabsbp-sbp-inspect-sur-des-fichiers-sbp.md) Tester fabsbp sbp inspect sur des fichiers .sbp réels de l'atelier (tester, R-006)

## Livré

### M0 : Socle du dépôt et plan de recherche

- [R-001 M0 — Socle du dépôt et plan de recherche](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md) · livrée le 2026-11-29
  Préparer le dépôt, la documentation, les frontières d’architecture et le plan de recherche, exclusivement hors ligne.

## Écarté

- [R-013 Contrat facultatif de métadonnées FAO externe](roadmap/items/R-013-contrat-de-metadonnees-fao-externe.md)
  Écarté : interopérabilité dédiée avec un logiciel de FAO maison retirée ; FabSBP consomme directement les fichiers OpenSBP (.sbp) standard.
