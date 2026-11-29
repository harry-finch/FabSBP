---
id: R-010
titre: "M8 — Moteur d’exécution et harnais CLI sur faux matériel"
resume: "Tester le cycle complet d’exécution et le harnais CLI supervisé sur le contrôleur simulé en consommant les contrats de profil et de préparation."
statut: idee
jalon: M8
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Implémenter la machine à états complète d’exécution sur le faux contrôleur (`R-004`) en consommant `ExecutionPlan` (`R-006`), le journal (`R-007`), l’estimateur (`R-008`), les contrats `MachineProfile` / `JobSetupState` (`R-009`) et les états d’interface validés sur la maquette `R-027` (`M7B`).
- Fournir un harnais CLI opérateur minimal et déterministe permettant de piloter et d’inspecter les transitions (chargement, prévol, file, pause confirmée, intervention manuelle simulée, reprise, arrêt, perte USB, redémarrage) avant les essais matériels `M10` et `M11`.
- Injecter systématiquement les pannes ; autorité matérielle inchangée au niveau 2.

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M8, aligné sur la maquette `M7B` et le dé-risquage CLI `M10`/`M11`. Élément en statut `idee`.
