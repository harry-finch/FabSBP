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

- Construire dans la coquille `R-011` un poste de conduite clair, calme et agréable (`controller-ux-ui`, `fab-design-system`, `ux-modern-expert`, `web-design-guidelines`) : coordonnées machine et travail (`tabular-nums`) avec indicateurs explicites de confiance par axe, aperçu trajectoire (distinction franche *position mesurée vs estimée*, marqueurs origine machine XY et origine travail, trajet exécuté vs restant), temps écoulé/restant et progression, ainsi qu’un état vide soigné avant chargement d’un `.sbp` (`fab-illustration-system`).
- Intégrer sur faux matériel les panneaux de pause programmée, d’intervention manuelle, de variation d’avance, de simulation de reprise et les panneaux experts/diagnostics à divulgation progressive avec infobulles métier explicites.
- Aucune commande de mouvement réel ; revue dédiée de frictions cognitives, hiérarchie visuelle, accessibilité WCAG AA / compilateur Svelte et sécurité clavier. Dépend de `R-011`.

## Source et état

Source : découpage de M9 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9). Élément en statut `idee`.
