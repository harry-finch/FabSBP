---
id: R-011
titre: "M9.1 — Socle Tauri/Svelte 5, démon isolé et système de design Fab"
resume: "Encapsuler dans Tauri v2 la maquette Svelte 5 validée en M7B et la relier par socket Unix NDJSON au processus fabsbp-daemon lancé automatiquement."
statut: livree
jalon: M9
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Transformer la maquette navigateur validée en `M7B` en véritable application bureau macOS (`Tauri v2`) sans réécrire l’interface, tout en garantissant l’isolation stricte de l’architecture (`ADR-0001`) : le moteur vit dans un processus `fabsbp-daemon` séparé lancé par Tauri, capable de survivre à un crash ou à une fermeture de fenêtre UI et de laisser l’interface s’y reconnecter proprement.

## Inclus

- Projet `Tauri v2` (`src-tauri/`) encapsulant directement le dossier `ui/` (`Svelte 5 + TypeScript`, Variante A validée en `M7B`, jetons `fab-design-system` sombre/clair, figure Hairline `gantry`, logo portique).
- Lancement automatique par `Tauri v2` du binaire `fabsbp-daemon` en **processus enfant séparé** communiquant via socket Unix local NDJSON versionné (conformément à `ADR-0001`), avec reconnexion automatique si l’UI redémarre alors que le démon tourne encore.
- Remplacement du simulateur d’états en mémoire par un client IPC typé exposant les 5 domaines d’état réels (`ProgramState`, `ControllerState`, `MachineState`, `JobSetupState`, `ExecutionState`) issus du démon en mode hors ligne / faux matériel.
- **Fonctionnement non bloquant machine éteinte / débranchée** : l’application s’ouvre et reste pleinement utilisable hors ligne (chargement/inspection de `.sbp`, profils, journaux, simulation) avec un indicateur clair `Hors ligne` / `Connexion…` / `En ligne` / `Liaison perdue` (distinct pour `V2xx` et `SpindleControl`) ; allumer, éteindre ou débrancher la ShopBot ne fait jamais planter ni bloquer l’application, et toute coupure dégrade proprement la confiance physique (`MachineState`).
- Vérification en fenêtre native macOS des garde-fous `controller-ux-ui` : neutralisation de tout jog/maintien sur `window.blur`, zones de déplacement de fenêtre sans interférence avec `Pause`/`Stop`, raccourci `Espace` = Pause uniquement, et comportement propre à la fermeture de l’application (arrêt propre si repos, avertissement/survie démon si tâche simulée active).

## Hors périmètre

- Toute commande de mouvement réel ou écriture matérielle sur la ShopBot (en `M9`, l’application reste câblée sur faux contrôleur / `LEVEL 0` ou lecture seule ; le passage matériel bureau commence en `M12`).
- Les panneaux avancés d’aperçu trajectoire en direct, de diagnostic expert et de reprise (`R-024`), l’assistant profil (`R-025`) et la préparation guidée (`R-012`).

## Dépendances

- `R-027` (`M7B` maquette validée), `R-022` (`M3.1` + `ADR-0001`), `R-010` (`M8` moteur dans `fabsbp-daemon`), et dé-risquage matériel préalable `R-014` (`M10`) + `R-015` (`M11`).

## Critères d'acceptation

- L’application bureau `Tauri v2` se lance sur macOS, démarre `fabsbp-daemon` en processus séparé et affiche l’état IPC réel dans l’interface `M7B` sans régression visuelle (sombre + clair, FR/EN, `mm`/pouces).
- Un test de résilience démontre que tuer ou fermer brutalement la fenêtre UI ne détruit ni l’état ni le journal du démon, et qu’une réouverture de l’UI se reconnecte sur la session active.
- Perdre le focus fenêtre (`window.blur`) relâche immédiatement toute commande temporaire ; `Espace` ne lance jamais de mouvement.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cd ui && npm run check && npm run build` et le build Tauri passent sans erreur.

## Vérifications de l'utilisateur

- Lancer l’application bureau macOS Tauri v2, vérifier la connexion au démon isolé, tester la perte de focus fenêtre et le redémarrage de l’UI pendant une session simulée.
