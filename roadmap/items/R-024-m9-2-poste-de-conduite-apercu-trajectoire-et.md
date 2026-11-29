---
id: R-024
titre: "M9.2 — Poste de conduite, aperçu trajectoire et diagnostics"
resume: "Afficher coordonnées, confiance, aperçu outil/origines, progression et panneaux pause/reprise/avance sur faux matériel."
statut: idee
jalon: M9
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Construire dans la coquille `R-011` la vue principale de conduite : coordonnées machine et travail avec indicateurs de confiance, aperçu trajectoire (position outil simulée/lue, marqueurs origine machine et origine travail, trajet exécuté vs restant), temps écoulé/restant et progression.
- Intégrer sur faux matériel les panneaux de pause programmée, d’intervention manuelle, de variation d’avance, de simulation de reprise et les panneaux experts/diagnostics à divulgation progressive avec info-bulles métier.
- Aucune commande de mouvement réel ; revue dédiée de hiérarchie visuelle, vocabulaire, accessibilité et cohérence. Dépend de `R-011`.

## Source et état

Source : découpage de M9 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9). Élément en statut `idee`.
