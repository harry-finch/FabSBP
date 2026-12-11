<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

Cadrage : `FABSBP_MASTER_PROMPT_v1.2.md`, adopté par l’utilisateur le 29 novembre 2026 et décliné dans `roadmap/` sur **21 jalons** (`M0` à `M17`, avec porte d’arbitrage V2xx en `M4.2`, maquette interactive UX/UI validée en `M7B` avant le moteur `M8`, dé-risquage matériel supervisé `M10`–`M11` depuis macOS avant l’intégration bureau `M9`–`M9A`, séparation de sécurité entre zéros manuels et palpage Z motorisé en `M12`, et retrait de l’interopérabilité FAO externe).

Chaque élément est spécifié, implémenté puis validé explicitement par l’utilisateur (voir le tableau d’avancement ci-dessous et [STATUS.md](STATUS.md)) sans jamais inventer les faits du protocole V2xx. Chaque élévation d’autorité matérielle (`LEVEL 0` → `LEVEL 8`) exige l’accord explicite prévu par le prompt.

Pour évaluer la qualité d’usinage, [R-032](roadmap/items/R-032-cercles-opensbp-complets-dans-le-flux-v2xx.md) prépare hors ligne le cercle de la première coupe M16. [R-036](roadmap/items/R-036-comparer-la-qualite-des-pieces-fabsbp-et-sb3.md) réutilise cette éprouvette en M17 pour comparer FabSBP et SB3 sur la même ShopBot. Les mesures serviront à choisir les améliorations de trajectoire à retenir.

**Avancement : 26 livrés sur 40** (65 %)

## Restant à faire

1. **[R-032 Cercles OpenSBP complets dans le flux V2xx](roadmap/items/R-032-cercles-opensbp-complets-dans-le-flux-v2xx.md)** · À tester · jalon M16
   Vérifier hors ligne le parcours réellement encodé pour un cercle CG complet, deux demi-arcs et un cercle en cordes avant de retenir le témoin de première coupe.
2. **[R-033 Carte des avances prévues et avance par dent](roadmap/items/R-033-carte-des-avances-prevues-et-avance-par-dent.md)** · À tester
   Repérer avant la coupe où le plan V2xx ralentit et pourquoi. Calculer l’avance par dent indicative lorsque le régime et le nombre de dents sont renseignés.
3. **[R-034 Tolérance de contour et fidélité des angles](roadmap/items/R-034-tolerance-de-contour-et-fidelite-des-angles.md)** · À tester
   Exprimer en millimètres l’écart géométrique autorisé. Vérifier séparément la discrétisation des arcs et les raccordements entre segments.
4. **[R-035 Anticipation des trajectoires et dynamique par axe](roadmap/items/R-035-anticipation-des-trajectoires-et-dynamique-par.md)** · À tester
   Planifier l’avance selon les limites de chaque axe, la courbure et les mouvements à venir. Évaluer les rampes en S sur un défaut de vibration reproductible.
5. **[R-041 Confirmer le palpage Z et le départ du programme](roadmap/items/R-041-confirmer-le-palpage-z-et-le-depart-du-programme.md)** · À tester
   Vérifier la cale, la pince et la surface sous la fraise avant de palper. Confirmer les protections et l’accès à l’arrêt d’urgence avant chaque nouveau départ.
6. **[R-018 M14 — Validation de la reprise sans usinage](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md)** · À tester · jalon M14
   Éprouver en conditions réelles sans coupe tous les scénarios d’interruption, de perte de confiance et de reprise (rapide ou guidée) à partir du journal durable.
7. **[R-029 Origines de travail mémorisées par fichier / gabarit (restaurables après référencement absolu)](roadmap/items/R-029-origines-de-travail-memorisees-par-fichier.md)** · À tester · jalon M12
   Mémoriser le décalage d’origine travail en coordonnées machine absolues (par fichier .sbp ou repère nommé) afin de le restaurer explicitement après un référencement machine, avec prise en charge future d’un fin de course Z.
8. **[R-019 M15 — Intégration de la broche et des sorties](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md)** · À tester · jalon M15
   Activer sous supervision le pilotage natif de l’électrobroche HSD (OUT1/OUT4 sur COM6 + vitesse RPM Modbus RTU sur COM7) et la commande d’aspiration si câblée.
9. **[R-028 Palette de commandes clavier (⌘K) et outils de debug](roadmap/items/R-028-palette-de-commandes-clavier-k-et-outils-de.md)** · À tester · jalon M9
   Ajouter une palette clavier (⌘K) pour la navigation rapide, le diagnostic temps réel (ST50, COM7, tampon, export) et l’accès sécurisé aux panneaux machine sans exécution physique aveugle.
10. **[R-031 Télécommande web mobile (téléphone / tablette) protégée par mot de passe de session](roadmap/items/R-031-telecommande-web-mobile-telephone-tablette.md)** · À tester · jalon M9
   Exposer sur demande une interface web locale (API + page mobile dans le démon) protégée par mot de passe temporaire de session pour déplacer la fraise, lancer un palpage Z et mettre en pause ou arrêter un usinage depuis un téléphone ou une tablette sur le Wi-Fi atelier.
11. **[R-020 M16 — Premier usinage sur matériau sacrifiable](roadmap/items/R-020-m16-premier-usinage-sur-materiau-sacrifiable.md)** · Spécifiée · jalon M16
   Réaliser depuis macOS la première coupe supervisée dans du MDF ou contreplaqué de chute (carré 40 × 40 mm + cercle/poche 2–3 mm) avec contrôle dimensionnel et pause/reprise maîtrisée.
12. **[R-021 M17 — Campagne de validation pour l’atelier](roadmap/items/R-021-m17-campagne-de-validation-pour-l-atelier.md)** · Spécifiée · jalon M17
   Exécuter la campagne représentative de qualification sur le Mac d’atelier (vrais .sbp VCarve, tâches longues, multi-outils, reprises, sauvegardes) et documenter les risques résiduels.
13. **[R-036 Comparer la qualité des pièces FabSBP et SB3](roadmap/items/R-036-comparer-la-qualite-des-pieces-fabsbp-et-sb3.md)** · Spécifiée · jalon M17
   Réutiliser l’éprouvette M16, puis comparer en M17 les cotes, les marques et la durée sur au moins trois pièces par logiciel dans les mêmes conditions.
14. **[R-037 Étudier la carte de hauteur pour la gravure en V](roadmap/items/R-037-etudier-la-carte-de-hauteur-pour-la-gravure-en-v.md)** · Spécifiée
   Évaluer hors ligne l’effet d’un défaut de planéité sur une gravure de surface, puis décider sur mesures si une compensation Z mérite une qualification atelier.

## Actions à faire

- [ ] [A-028](roadmap/actions/A-028-relire-le-trace-decode-du-cercle-r-032-pour-la.md) Relire le tracé décodé du cercle R-032 pour la préparation M16 (tester, R-032)
- [ ] [A-029](roadmap/actions/A-029-tester-la-carte-des-avances-prevues-et-l-avance.md) Tester la carte des avances prévues et l’avance par dent (R-033) (tester, R-033)
- [ ] [A-030](roadmap/actions/A-030-examiner-les-modes-de-contour-et-l-ecart-annonce.md) Examiner les modes de contour et l’écart annoncé dans l’aperçu (R-034) (tester, R-034)
- [ ] [A-031](roadmap/actions/A-031-verifier-le-profil-dynamique-par-axe-et-le.md) Vérifier le profil dynamique par axe et le comparateur look-ahead hors ligne (R-035) (tester, R-035)
- [ ] [A-032](roadmap/actions/A-032-essayer-les-confirmations-de-palpage-et-de.md) Essayer les confirmations de palpage et de départ en simulation (tester, R-041)
- [ ] [A-033](roadmap/actions/A-033-executer-la-campagne-m14-de-reprise-en-air.md) Exécuter la campagne M14 de reprise en l’air (5 scénarios) sur la ShopBot (tester, R-018)
- [ ] [A-034](roadmap/actions/A-034-tester-les-origines-de-travail-memorisees-r-029.md) Essayer la mémorisation et la restauration des repères XY (R-029) (tester, R-029)
- [ ] [A-035](roadmap/actions/A-035-executer-la-qualification-m15-broche-hsd.md) Exécuter la qualification M15 broche HSD & sorties (LEVEL 7, après validation M14) (tester, R-019)
- [ ] [A-036](roadmap/actions/A-036-essayer-la-palette-clavier-k-et-l-export.md) Essayer la palette clavier (⌘K) et l’export diagnostic en simulation (R-028) (tester, R-028)
- [ ] [A-037](roadmap/actions/A-037-essayer-le-jog-mobile-par-pas-maintien-et-la.md) Essayer le jog mobile par pas/maintien et la reprise de main au poste (R-031) (tester, R-031)
- [ ] [A-038](roadmap/actions/A-038-tester-le-palpage-z-mobile-et-pause-stop-sur-un.md) Tester le palpage Z mobile et Pause/Stop sur un programme simulé (R-031) (tester, R-031)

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

### Sans jalon

- [R-040 Clarifier les libellés de connexion, d’avance et de pause](roadmap/items/R-040-clarifier-les-libelles-de-connexion-d-avance-et.md) · livrée le 2026-12-04
  Réserver « Prêt à démarrer » au départ autorisé, simplifier le libellé d’avance et afficher la progression connue lors d’une pause.
- [R-039 Expliquer chaque blocage là où l’opérateur peut agir](roadmap/items/R-039-expliquer-chaque-blocage-la-ou-l-operateur-peut.md) · livrée le 2026-12-04
  Donner une explication complète dans le guidage, un rappel court près de Démarrer et un accès direct au réglage concerné. Garder les alarmes actives visibles.
- [R-038 Adapter les panneaux à la préparation, à l’exécution et à la pause](roadmap/items/R-038-adapter-les-panneaux-a-la-preparation-a-l.md) · livrée le 2026-12-04
  Replier les commandes manuelles peu utiles pendant l’exécution, mémoriser les panneaux épinglés et garder Pause et Stop à leur place.

## Écarté

- [R-013 Contrat facultatif de métadonnées FAO externe](roadmap/items/R-013-contrat-de-metadonnees-fao-externe.md)
  Écarté : interopérabilité dédiée avec un logiciel de FAO maison retirée ; FabSBP consomme directement les fichiers OpenSBP (.sbp) standard.
