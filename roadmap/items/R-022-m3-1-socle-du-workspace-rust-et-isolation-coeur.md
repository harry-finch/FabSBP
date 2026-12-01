---
id: R-022
titre: "M3.1 — Socle du workspace Rust et isolation cœur/démon"
resume: "Initialiser l’espace de travail Cargo multi-crates sans couplage UI et trancher l’isolation processus démon/interface."
statut: livree
jalon: M3
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Poser l’espace de travail Cargo multi-crates et trancher par ADR l’isolation entre le démon machine et la future interface graphique afin que toute la logique hors ligne (`OpenSBP`, `MachineProfile`, rejeu protocole, journal) s’appuie sur des frontières compilées strictes, sans couplage à l’UI et sans dépendre de la disponibilité physique de la machine.

## Inclus

- Initialisation du `Cargo.toml` racine (workspace Rust, édition et dépendances partagées maîtrisées) et création des crates à responsabilités séparées (`fabsbp-core` pour les 5 états, `fabsbp-protocol`, `fabsbp-sbp`, `fabsbp-profile`, `fabsbp-journal`, `fabsbp-daemon`, `fabsbp-cli`) avec squelettes minimaux compilables.
- Décision d’architecture `docs/adr/ADR-0001-isolation-demon-et-ipc.md` définissant l’isolation processus entre le démon de contrôle et la future interface Tauri/Svelte (comportement garanti en cas de fermeture ou crash de l’UI, transport IPC local typé).
- Mise en place de la journalisation technique structurée (`tracing`) et des commandes de contrôle qualité (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`), référencées dans `README.md`, `AGENTS.md` et `docs/TESTING.md`.

## Hors périmètre

- Le décodeur de captures V2xx et le faux contrôleur (`R-004` en `M3.2`), le compilateur OpenSBP (`R-006` en `M5`) et l’implémentation complète des profils (`R-009` en `M7A`).
- Toute dépendance ou manifeste d’interface graphique (`package.json`, Tauri, Svelte — reportés à `R-011` en `M9.1`).
- Toute communication USB/série réelle avec le contrôleur ShopBot.

## Dépendances

- `R-001` (`M0` — socle du dépôt et frontières d’architecture). Indépendant des captures `M1`–`M2` afin de débloquer les chantiers hors ligne `R-006` (`M5`) et `R-009` (`M7A`).

## Critères d'acceptation

- `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo fmt --check` s’exécutent sans erreur ni avertissement sur macOS.
- L’inspection de `cargo metadata` / `cargo tree` confirme l’absence de toute dépendance graphique dans les crates du cœur et du démon, et l’absence de cycles entre domaines d’état.
- `docs/adr/ADR-0001-isolation-demon-et-ipc.md` tranche clairement le cycle de vie démon/UI et le canal IPC.

## Vérifications de l'utilisateur

- Examiner et valider le découpage des crates Cargo ainsi que le modèle d’isolation processus démon ↔ interface consigné dans `ADR-0001`.
