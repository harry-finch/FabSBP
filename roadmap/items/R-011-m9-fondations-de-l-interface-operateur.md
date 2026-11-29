---
id: R-011
titre: "M9.1 — Socle Tauri/Svelte 5, démon isolé et système de design Fab"
resume: "Intégrer dans Tauri v2 la maquette Svelte 5 validée en M7B et remplacer le simulateur d’états par la liaison IPC vers le démon isolé."
statut: idee
jalon: M9
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Reprendre sans réécriture les composants `Svelte 5` validés par l’utilisateur dans la maquette `R-027` (`M7B`), les encapsuler dans l’application bureau `Tauri v2` (`tauri-v2`, `svelte-core-bestpractices`) et remplacer le sélecteur de scénarios en mémoire par le client IPC typé relié au démon Rust isolé (`R-022`, `R-010`).
- Vérifier en environnement fenêtre natif macOS (et Windows) les garde-fous `controller-ux-ui` : gestion `window.blur`, zones de déplacement de fenêtre sans interférence avec `Pause`/`Stop`, survie/sécurité en cas de fermeture de l’UI.
- S’appuie sur un comportement contrôleur prouvé en `R-014` (`M10`) et `R-015` (`M11`), mais reste câblé en `M9` sur faux matériel ou lecture seule (aucune commande de mouvement réel avant `M12`).

## Source et état

Source : découpage de M9 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M9), adossé à la maquette préalable `R-027` (`M7B`). Élément en statut `idee`.
