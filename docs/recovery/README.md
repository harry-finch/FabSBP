# Architecture de reprise et journalisation

Ce dossier rassemble la conception et les règles de validation de la reprise après interruption (`M6` / [R-007](../../roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md), puis `M14` / [R-018](../../roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md)).

Sujets qui y seront documentés après les preuves protocole de `M2`–`M4.2` :

- taxonomie des classes de panne (coupure UI, redémarrage démon, déconnexion USB, arrêt d’urgence, perte d’alimentation, fichier source modifié) ;
- modèle de confiance physique (`MachineState` / `JobSetupState`) ;
- format du journal orienté ajout et stratégie de points de contrôle (`checkpoints`) ;
- sémantique de `RecoveryPlan` (reprise rapide vs reprise guidée avec recouvrement maîtrisé).

Principe invariant : la reprise n’est jamais un simple saut à la dernière ligne source lue.
