---
id: R-019
titre: "M15 — Intégration de la broche et des sorties"
resume: "Intégrer les sorties dangereuses après validation de l’exécution des mouvements et sous supervision."
statut: idee
jalon: M15
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Niveau 7 : procédure humaine explicite et supervisée pour la commande de l’électrobroche industrielle (VFD : démarrage, consigne/état si piloté, arrêt, états de défaut) et pour l’asservissement de l’aspiration des copeaux sur entrée/sortie du contrôleur lorsqu’il est câblé et qualifié.
- N’activer dans les séquences avant/après tâche du `MachineProfile` (`R-009`, `R-012`) chaque action de broche VFD ou d’aspiration qu’après son autorisation et sa validation matérielle propres ; une ligne de configuration ne vaut jamais autorité matérielle à elle seule.

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M15, précisé le 29 novembre 2026 avec les équipements atelier (VFD et aspiration asservie). Élément en statut `idee`.
