# État du projet

**Jalons en cours : `M1` ([R-002](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md), attente relevés atelier `A-005`) + fondations Rust hors ligne prêtes à valider (`R-022`, `R-009`, `R-006` en `a-tester`, 29/11/2026).** `M0` (`R-001`) livré. Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), contrat démon/IPC (`fabsbp-daemon`, [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), `MachineProfile` TOML & `JobSetupState` (`fabsbp-profile`, [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml)), compilateur OpenSBP (`fabsbp-sbp`), CLI (`fabsbp-cli`) ; recherche publique V2xx et kit de collecte atelier [docs/hardware/collecte-m1/](docs/hardware/collecte-m1/README.md). |
| Feuille de route | 1 livré sur 26 (`R-001` / `M0`, 4 %). 1 `en-cours` (`R-002` / `M1`), 3 `a-tester` (`R-022` / `M3.1`, `R-009` / `M7A`, `R-006` / `M5`), 3 `specifiee` (`R-003`, `R-023`, `R-027`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états et isolation processus démon ↔ UI (`ADR-0001` proposée) ; aucun couplage graphique vérifié par `cargo tree`. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` avec commits locaux prêts (non poussés, en attente d’accord). |
| Version à essayer | CLI Rust locale (`cargo run -p fabsbp-cli -- info`, `profile validate …`, `sbp inspect …`) ; aucune interface graphique (`ui/`) pour l’instant. |
| Identité FabBoard | Figure `gantry` validée (`A-001`), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | `cargo test --workspace` : 17 verts (`3 core`, `2 daemon`, `6 profile`, `1 protocol`, `5 sbp`) ; `cargo clippy --workspace --all-targets -- -D warnings` et `cargo fmt --all -- --check` : 0 erreur ; `fabboard roadmap lint` : conforme. |
| Vérifié | Compilation, formatage, clippy pedantic, tests unitaires déterministes (aller-retour TOML, invalidation confiance, compilation OpenSBP mm/pouces + rejet `GOTO`/`ON INP`), exécution CLI locale et syntaxe `collecte-macos-usb.sh` le 29 novembre 2026. |
| Non vérifié | Relevés physiques ShopBot PRS (~2011), identifiants `VID`/`PID`, énumération USB macOS, fichiers `.sbp` réels de l’atelier, protocole filaire V2xx, mouvements, broche VFD, palpage Z et reprise. Aucun essai machine réalisé. |
| Autorité matérielle | `LEVEL 0 — OFFLINE / PASSIVE ONLY` (voir [docs/SAFETY.md](docs/SAFETY.md)) : aucune commande envoyée au contrôleur. |

## Points ouverts

- Les données physiques de [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) portent 15 champs `placeholder` explicites en attente de la collecte atelier `M1` (`A-005`).
- Le compilateur `fabsbp-sbp` est éprouvé sur 2 fixtures synthétiques et devra être vérifié sur les fichiers `.sbp` réels de l’atelier dès `A-005` / `A-008`.
- Les commits locaux sur `research/v2xx-protocol` ne sont pas encore poussés vers `origin` (règle post-`M0`).

## À suivre

- En cours : [R-002 — M1](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md) (`A-005`).
- À tester / valider : [R-022](roadmap/items/R-022-m3-1-socle-du-workspace-rust-et-isolation-coeur.md) (`A-006`), [R-009](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md) (`A-007`), [R-006](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md) (`A-008`).
