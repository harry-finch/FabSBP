---
id: R-011
titre: "M9.1 — Socle Tauri/Svelte 5, démon isolé et système de design Fab"
resume: "Poser l’application Tauri v2 / Svelte 5 reliée au démon isolé sur la base de fab-design-system et des règles de sécurité ergonomique controller-ux-ui."
statut: idee
jalon: M9
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Valider et poser l’architecture `Tauri v2 + Svelte 5 (runes) + TypeScript` reliée par IPC typé au démon Rust isolé (`R-022`, `R-010`), en s’appuyant sur un comportement contrôleur désormais prouvé par `R-014` et `R-015` (skills `tauri-v2` et `svelte-core-bestpractices`).
- Partir du socle et des jetons `fab-design-system` (liseré `#38BDF8` de 2 px, anatomie 3 colonnes sans défilement global, thème sombre de référence et thème clair, i18n FR/EN) subordonnés aux garde-fous de `controller-ux-ui` : bandeau d’état critique permanent, asymétrie *arrêt immédiat sans confirmation vs démarrage armé*, sécurité clavier/focus/`window.blur` et saisies numériques validées explicitement.
- Câbler uniquement sur faux matériel ou lecture seule (aucune commande de mouvement réel dans `M9`).

## Source et état

Source : découpage de M9 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9). Élément en statut `idee`.
