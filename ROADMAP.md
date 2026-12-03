<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

Cadrage : `FABSBP_MASTER_PROMPT_v1.2.md`, adopté par l’utilisateur le 29 novembre 2026 et affiné dans `roadmap/` en **26 éléments actifs sur 21 jalons** (`M0` à `M17`, avec porte d’arbitrage V2xx en `M4.2`, maquette interactive UX/UI validée en `M7B` avant le moteur `M8`, dé-risquage matériel supervisé `M10`–`M11` depuis macOS avant l’intégration bureau `M9`–`M9A`, séparation de sécurité entre zéros manuels et palpage Z motorisé en `M12`, et retrait de l’interopérabilité FAO externe).

Aucun jalon n’est déclaré livré ; chaque élément est spécifié et validé par vagues avant développement, sans jamais inventer les faits du protocole V2xx. La mise d’équerre documentaire ne vaut ni achèvement de `M0` ni autorisation matérielle. Chaque passage de jalon exige l’accord explicite prévu par le prompt.

**Avancement : 23 livrés sur 30** (77 %)

## Restant à faire

1. **[R-018 M14 — Validation de la reprise sans usinage](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md)** · Spécifiée · jalon M14
   Éprouver en conditions réelles sans coupe tous les scénarios d’interruption, de perte de confiance et de reprise (rapide ou guidée) à partir du journal durable.
2. **[R-019 M15 — Intégration de la broche et des sorties](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md)** · Spécifiée · jalon M15
   Activer sous supervision le pilotage natif de l’électrobroche HSD (OUT1/OUT4 sur COM6 + vitesse RPM Modbus RTU sur COM7) et la commande d’aspiration si câblée.
3. **[R-020 M16 — Premier usinage sur matériau sacrifiable](roadmap/items/R-020-m16-premier-usinage-sur-materiau-sacrifiable.md)** · Spécifiée · jalon M16
   Réaliser depuis macOS la première coupe supervisée dans du MDF ou contreplaqué de chute (carré 40 × 40 mm + cercle/poche 2–3 mm) avec contrôle dimensionnel et pause/reprise maîtrisée.
4. **[R-021 M17 — Campagne de validation pour l’atelier](roadmap/items/R-021-m17-campagne-de-validation-pour-l-atelier.md)** · Spécifiée · jalon M17
   Exécuter la campagne représentative de qualification sur le Mac d’atelier (vrais .sbp VCarve, tâches longues, multi-outils, reprises, sauvegardes) et documenter les risques résiduels.
5. **[R-028 Palette de commandes clavier (⌘K) et outils de debug](roadmap/items/R-028-palette-de-commandes-clavier-k-et-outils-de.md)** · Idée · jalon M9
   Ajouter une palette clavier (⌘K) pour la navigation rapide, le diagnostic temps réel (ST50, COM7, tampon, export) et l’accès sécurisé aux panneaux machine sans exécution physique aveugle.
6. **[R-029 Origines de travail mémorisées par fichier / gabarit (restaurables après référencement absolu)](roadmap/items/R-029-origines-de-travail-memorisees-par-fichier.md)** · Idée · jalon M12
   Mémoriser le décalage d’origine travail en coordonnées machine absolues (par fichier .sbp ou repère nommé) afin de le restaurer explicitement après un référencement machine, avec prise en charge future d’un fin de course Z.
7. **[R-031 Télécommande web mobile (téléphone / tablette) protégée par mot de passe de session](roadmap/items/R-031-telecommande-web-mobile-telephone-tablette.md)** · Idée · jalon M9
   Exposer sur demande une interface web locale (API + page mobile dans le démon) protégée par mot de passe temporaire de session pour déplacer la fraise, lancer un palpage Z et mettre en pause ou arrêter un usinage depuis un téléphone ou une tablette sur le Wi-Fi atelier.

## Livré

### M0 : Socle du dépôt et plan de recherche

- [R-001 M0 — Socle du dépôt et plan de recherche](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md) · livrée le 2026-11-29
  Préparer le dépôt, la documentation, les frontières d’architecture et le plan de recherche, exclusivement hors ligne.

### M1 : Recherche statique et identification du matériel

- [R-002 M1 — Recherche statique, matériel et corpus OpenSBP atelier](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md) · livrée le 2026-12-01
  Identifier le contrôleur, le poste Windows SB3 et l’énumération USB macOS, et collecter un corpus réel de fichiers .sbp et configurations sans envoyer de commande.

### M2 : Observation passive des communications

- [R-003 M2 — Observation passive des communications](roadmap/items/R-003-m2-observation-passive-des-communications.md) · livrée le 2026-12-01
  Observer les échanges entre SB3 et le contrôleur ; SB3 reste l’émetteur et l’utilisateur commande la machine.

### M3 : Socle Rust, rejeu du protocole et faux contrôleur

- [R-022 M3.1 — Socle du workspace Rust et isolation cœur/démon](roadmap/items/R-022-m3-1-socle-du-workspace-rust-et-isolation-coeur.md) · livrée le 2026-12-01
  Initialiser l’espace de travail Cargo multi-crates sans couplage UI et trancher l’isolation processus démon/interface.
- [R-004 M3.2 — Rejeu du protocole et faux contrôleur](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md) · livrée le 2026-12-01
  Créer le lecteur de captures, les jeux d’essai et un contrôleur V2xx simulé déterministe pour tester le pilote sans machine.

### M4 : Connexion en lecture seule et porte de viabilité V2xx

- [R-023 M4.2 — Porte de viabilité V2xx et arbitrage d’architecture](roadmap/items/R-023-m4-2-porte-de-viabilite-v2xx-et-arbitrage-d.md) · livrée le 2026-12-03
  Évaluer sur preuves la faisabilité du contrôle direct V2xx (issues A/B/C/D) et le transport USB macOS avant de développer le moteur complet.
- [R-005 M4.1 — Connexion réelle en lecture seule](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) · livrée le 2026-12-03
  Connecter FabSBP depuis macOS uniquement pour des requêtes dont l’innocuité et le caractère de lecture seule sont prouvés.

### M5 : Lecture OpenSBP et plan d’exécution

- [R-006 M5 — Lecture OpenSBP et plan d’exécution](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md) · livrée le 2026-12-01
  Transformer hors ligne des fichiers OpenSBP représentatifs en plans d’exécution déterministes et inspectables.

### M6 : Journal durable et modèle de reprise

- [R-007 M6 — Journal durable et modèle de reprise](roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md) · livrée le 2026-12-02
  Mettre en place le journal d’exécution durable, les jalons, la gestion de la confiance physique et la génération d’un plan de reprise sûr.

### M7 : Estimation du temps et chronologie

- [R-008 M7 — Estimation du temps et chronologie](roadmap/items/R-008-m7-estimation-du-temps-et-chronologie.md) · livrée le 2026-12-02
  Calculer la progression à partir du plan d’exécution, la durée prévue, le temps restant et la chronologie exploitable par l’interface.

### M7A : Profils machine et contrats de préparation

- [R-009 M7A — Profils machine et contrats de préparation](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md) · livrée le 2026-12-01
  Définir hors ligne MachineProfile et les exigences de préparation, avec séparation des origines XY et de la référence Z.

### M7B : Maquette interactive UX/UI et validation des parcours

- [R-027 M7B — Maquette interactive UX/UI et validation des parcours](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md) · livrée le 2026-12-01
  Choisir la disposition parmi 2 variantes puis valider dans le navigateur une maquette Svelte 5 interactive des parcours clés avant de coder M8 et M9.

### M8 : Moteur d’exécution sur faux matériel

- [R-010 M8 — Moteur d’exécution et harnais CLI sur faux matériel](roadmap/items/R-010-m8-moteur-d-execution-sur-faux-materiel.md) · livrée le 2026-12-02
  Tester le cycle complet d’exécution et le harnais CLI supervisé sur le contrôleur simulé en consommant les contrats de profil, journal et chronologie.

### M10 : Premiers essais réels sans mouvement

- [R-014 M10 — Premiers essais réels sans mouvement via CLI supervisé](roadmap/items/R-014-m10-premiers-essais-reels-sans-mouvement.md) · livrée le 2026-12-03
  Exécuter depuis macOS, via le harnais CLI supervisé, des écritures contrôlées sans mouvement ni relais (0xF9, 0x81 avec restauration, et consigne RPM COM7 broche coupée).

### M11 : Premier mouvement d’axe contraint

- [R-015 M11 — Premier mouvement d’axe contraint via CLI supervisé](roadmap/items/R-015-m11-premier-mouvement-d-axe-contraint.md) · livrée le 2026-12-03
  Réaliser depuis macOS les premiers mouvements FabSBP lents et bornés (1 à 5 mm max à <= 10 mm/s) séparément sur X, Y et Z, avec mesure physique et test d’arrêt contrôlé.

### M9 : Fondations de l’interface opérateur

- [R-030 M9.4 — Prévisualisation 3D des trajectoires (bascule 2D/3D et contrôle visuel Z)](roadmap/items/R-030-m9-4-previsualisation-3d-des-trajectoires.md) · livrée le 2026-12-02
  Ajouter une vue 3D filaire WebGL en complément de la vue 2D pour inspecter les profondeurs Z, SafeZ, le volume du brut et les dépassements hors plateau sans impacter le démon.
- [R-025 M9.3 — Assistant initial et inspecteur de profil machine](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md) · livrée le 2026-12-02
  Guider la création et la modification d’un MachineProfile TOML dans l’app bureau sans formulaire intimidant, avec schémas techniques et résumé de préparation.
- [R-024 M9.2 — Poste de conduite, aperçu trajectoire et diagnostics](roadmap/items/R-024-m9-2-poste-de-conduite-apercu-trajectoire-et.md) · livrée le 2026-12-02
  Brancher le poste de conduite complet (coordonnées, confiance, aperçu trajectoire réel, ETA, pause/reprise/avance et diagnostics) sur le démon en faux matériel.
- [R-011 M9.1 — Socle Tauri/Svelte 5, démon isolé et système de design Fab](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md) · livrée le 2026-12-02
  Encapsuler dans Tauri v2 la maquette Svelte 5 validée en M7B et la relier par socket Unix NDJSON au processus fabsbp-daemon lancé automatiquement.

### M9A : Préparation guidée et séquences avant et après tâche

- [R-012 M9A — Préparation guidée et séquences avant et après tâche](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md) · livrée le 2026-12-02
  Exécuter pas à pas sur faux matériel les séquences structurées de préparation avant tâche et de dégagement/stationnement après tâche issues du profil.

### M12 : Déplacements manuels, zéros et référencement

- [R-026 M12.2 — Référencement machine et palpage Z motorisé](roadmap/items/R-026-m12-2-referencement-machine-et-palpage-z.md) · livrée le 2026-12-03
  Qualifier séparément les fins de course XY (IN2/IN3) et la platine Z (IN1), puis implémenter le référencement XY double passe et le double palpage Z supervisés.
- [R-016 M12.1 — Déplacements manuels et pose manuelle des zéros XY/Z](roadmap/items/R-016-m12-deplacements-manuels-et-fondations-des-zeros.md) · livrée le 2026-12-03
  Activer dans l’application bureau macOS le jogging manuel borné, GoToCoordinates, l’arrêt contrôlé immédiat et la pose manuelle séparée de X0, Y0 et Z0.

### M13 : Exécution automatique sans usinage

- [R-017 M13 — Exécution automatique sans usinage](roadmap/items/R-017-m13-execution-automatique-sans-usinage.md) · livrée le 2026-12-03
  Exécuter en l’air (broche coupée, sans fraise) un fichier .sbp réel validé depuis l’app bureau macOS avec préparation guidée, ETA live, pause, variation d’avance et arrêt propre.

## Écarté

- [R-013 Contrat facultatif de métadonnées FAO externe](roadmap/items/R-013-contrat-de-metadonnees-fao-externe.md)
  Écarté : interopérabilité dédiée avec un logiciel de FAO maison retirée ; FabSBP consomme directement les fichiers OpenSBP (.sbp) standard.
