<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

Cadrage : `FABSBP_MASTER_PROMPT_v1.2.md`, adopté par l’utilisateur le 29 novembre 2026.

Les 21 étapes sont reprises dans leur ordre d’origine. Aucun jalon n’est déclaré livré ; chaque élément reste une idée à spécifier et à valider avant développement. La mise d’équerre documentaire ne vaut ni achèvement de M0 ni autorisation matérielle. Chaque passage de jalon exige l’accord explicite prévu par le prompt.

**Avancement : 0 livrés sur 21** (0 %)

## Restant à faire

1. **[R-001 M0 — Socle du dépôt et plan de recherche](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md)** · Idée · jalon M0
   Préparer le dépôt, la documentation, les frontières d’architecture et le plan de recherche, exclusivement hors ligne.
2. **[R-002 M1 — Recherche statique et identification du matériel](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)** · Idée · jalon M1
   Identifier le contrôleur, le poste et les logiciels sans envoyer de commande à la machine.
3. **[R-003 M2 — Observation passive des communications](roadmap/items/R-003-m2-observation-passive-des-communications.md)** · Idée · jalon M2
   Observer les échanges entre SB3 et le contrôleur ; SB3 reste l’émetteur et l’utilisateur commande la machine.
4. **[R-004 M3 — Rejeu du protocole et faux contrôleur](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md)** · Idée · jalon M3
   Créer les outils de rejeu et un contrôleur simulé pour tester le pilote sans machine.
5. **[R-005 M4 — Connexion réelle en lecture seule](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md)** · Idée · jalon M4
   Connecter FabSBP uniquement pour des requêtes dont l’innocuité et le caractère de lecture seule sont établis.
6. **[R-006 M5 — Lecture OpenSBP et plan d’exécution](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md)** · Idée · jalon M5
   Transformer hors ligne des fichiers OpenSBP représentatifs en plans d’exécution déterministes et inspectables.
7. **[R-007 M6 — Journal durable et modèle de reprise](roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md)** · Idée · jalon M6
   Construire hors ligne le journal, les points de reprise et la reconstruction de l’état logique avant toute exécution de mouvement.
8. **[R-008 M7 — Estimation du temps et chronologie](roadmap/items/R-008-m7-estimation-du-temps-et-chronologie.md)** · Idée · jalon M7
   Calculer hors ligne les durées et la progression à partir du plan d’exécution.
9. **[R-009 M7A — Profils machine et contrats de préparation](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md)** · Idée · jalon M7A
   Définir hors ligne MachineProfile et les exigences de préparation, avec séparation des origines XY et de la référence Z.
10. **[R-010 M8 — Moteur d’exécution sur faux matériel](roadmap/items/R-010-m8-moteur-d-execution-sur-faux-materiel.md)** · Idée · jalon M8
   Tester le cycle complet d’exécution sur le contrôleur simulé en consommant les contrats de profil et de préparation.
11. **[R-011 M9 — Fondations de l’interface opérateur](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md)** · Idée · jalon M9
   Construire l’interface opérateur sur des services simulés ou en lecture seule, avec le langage visuel partagé.
12. **[R-012 M9A — Préparation guidée et séquences avant et après tâche](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md)** · Idée · jalon M9A
   Exécuter sur faux matériel les actions structurées de préparation et de fin de tâche issues du profil.
13. **[R-013 M9B — Contrat facultatif d’interopérabilité FabCAM](roadmap/items/R-013-m9b-contrat-facultatif-d-interoperabilite-fabcam.md)** · Idée · jalon M9B
   Consommer des métadonnées de préparation versionnées tout en restant autonome pour les fichiers .sbp ordinaires.
14. **[R-014 M10 — Premiers essais réels sans mouvement](roadmap/items/R-014-m10-premiers-essais-reels-sans-mouvement.md)** · Idée · jalon M10
   Essayer uniquement les interactions sans mouvement dont le protocole et la sécurité ont été établis.
15. **[R-015 M11 — Premier mouvement d’axe contraint](roadmap/items/R-015-m11-premier-mouvement-d-axe-contraint.md)** · Idée · jalon M11
   Réaliser le premier mouvement FabSBP minime et lent, selon un protocole approuvé et supervisé.
16. **[R-016 M12 — Déplacements manuels et fondations des zéros](roadmap/items/R-016-m12-deplacements-manuels-et-fondations-des-zeros.md)** · Idée · jalon M12
   Ajouter déplacements manuels limités, positionnement et établissement explicite des références prises en charge.
17. **[R-017 M13 — Exécution automatique sans usinage](roadmap/items/R-017-m13-execution-automatique-sans-usinage.md)** · Idée · jalon M13
   Exécuter un petit plan validé sans broche ni coupe, avec profil et préparation contrôlés.
18. **[R-018 M14 — Validation de la reprise sans usinage](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md)** · Idée · jalon M14
   Éprouver reprise rapide et récupération guidée par des interruptions maîtrisées sans coupe.
19. **[R-019 M15 — Intégration de la broche et des sorties](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md)** · Idée · jalon M15
   Intégrer les sorties dangereuses après validation de l’exécution des mouvements et sous supervision.
20. **[R-020 M16 — Premier usinage sur matériau sacrifiable](roadmap/items/R-020-m16-premier-usinage-sur-materiau-sacrifiable.md)** · Idée · jalon M16
   Réaliser une petite coupe supervisée avec outil et fichier connus et paramètres prudents.
21. **[R-021 M17 — Campagne de validation pour l’atelier](roadmap/items/R-021-m17-campagne-de-validation-pour-l-atelier.md)** · Idée · jalon M17
   Définir puis exécuter une campagne représentative avec critères d’acceptation et risques résiduels documentés.

## Actions à faire

- [ ] [A-001](roadmap/actions/A-001-examiner-le-portique-de-la-carte-fabsbp.md) Examiner le portique de la carte FabSBP (tester)
- [ ] [A-002](roadmap/actions/A-002-valider-la-mise-d-equerre-de-fabsbp.md) Valider la mise d’équerre de FabSBP (valider)
