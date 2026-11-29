---
id: R-011
titre: "M9.1 — Socle Tauri/Svelte, démon isolé et jetons d’atelier"
resume: "Poser l’application Tauri/Svelte reliée au démon isolé et implanter le socle visuel partagé professional-workshop-ui sans commande réelle."
statut: idee
jalon: M9
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Valider et poser l’architecture Tauri + Svelte/TypeScript reliée par IPC au démon Rust isolé (`R-022`, `R-010`), en s’appuyant sur un comportement contrôleur désormais prouvé par `R-014` et `R-015`.
- Implanter les jetons, la densité bureau et la hiérarchie sombre sobre de `professional-workshop-ui` associés aux règles de sécurité de `controller-ux-ui` (bandeau d’état critique permanent : connexion, autorité, confiance des coordonnées, alertes).
- Câbler uniquement sur faux matériel ou lecture seule (aucune commande de mouvement réel dans `M9`).

## Source et état

Source : découpage de M9 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9). Élément en statut `idee`.
