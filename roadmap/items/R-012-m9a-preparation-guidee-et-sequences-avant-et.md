---
id: R-012
titre: "M9A — Préparation guidée et séquences avant et après tâche"
resume: "Exécuter sur faux matériel les actions structurées de préparation et de fin de tâche issues du profil."
statut: idee
jalon: M9A
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Modéliser et exécuter sur faux matériel les étapes structurées de préparation et de fin de tâche issues du profil : référencement XY, origine travail XY, référence Z, vérifications outil/bridage/aspiration, confirmations opérateur, dégagement et stationnement, avec leur niveau d’autorité requis.
- Accompagner les étapes spatialement critiques de schémas explicites (`fab-technical-diagram` en mode `comparison` / `process` : origine XY coin vs butée fixe, référence Z dessus brut vs martyr, mise en place de la platine Z) et d’une ergonomie pas-à-pas fluide (`ux-modern-expert`, `controller-ux-ui`).
- Prévoir un éditeur visuel de séquences cohérent ; les étapes marquées satisfaites dépendent toujours de la confiance réelle dans `MachineState`. Journaliser les transitions ; garder les scripts OpenSBP avancés désactivés et inexécutables. Aucune écriture de sortie ni mouvement réel.

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9A. Élément en statut `idee`.
