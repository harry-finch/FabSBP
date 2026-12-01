# État du projet

**Jalons livrés : `M0` (`R-001`) et `M3.1` (`R-022`). Jalons prêts à valider (`a-tester`) : `M1` ([R-002](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)), `M7A` ([R-009](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md)) et `M5` ([R-006](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md)) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), contrat démon/IPC (`fabsbp-daemon`, [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), `MachineProfile` TOML & `JobSetupState` (`fabsbp-profile`, [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 2), compilateur OpenSBP `fabsbp-sbp-0.2` éprouvé sur les fichiers VCarve réels de l’atelier, CLI (`fabsbp-cli`) ; relevés M1 intégrés dans [docs/hardware/SHOPBOT_2011.md](docs/hardware/SHOPBOT_2011.md), [docs/protocol/V2XX_RESEARCH.md](docs/protocol/V2XX_RESEARCH.md) et [tests/fixtures/sbp/atelier/](tests/fixtures/sbp/README.md). |
| Feuille de route | 2 livrés sur 26 (`R-001` / `M0`, `R-022` / `M3.1`, 8 %). 3 `a-tester` (`R-002` / `M1`, `R-009` / `M7A`, `R-006` / `M5`), 3 `specifiee` (`R-003` / `M2`, `R-023` / `M4.2`, `R-027` / `M7B`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états et isolation processus démon ↔ UI ([ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) validée via `A-006`) ; double liaison USB Silicon Labs CP210x `VID_10C4`/`PID_83C4` confirmée (`ShopBot Controller` COM6 fw `222` + `SpindleControl` COM7) avec visibilité `ioreg` sur macOS sans pilote noyau requis (voie `rusb`/`nusb` user-space). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` avec commits locaux prêts (non poussés, en attente d’accord). |
| Version à essayer | CLI Rust locale (`cargo run -p fabsbp-cli -- info`, `profile validate profiles/shopbot-prs-atelier.toml`, `sbp inspect tests/fixtures/sbp/atelier/tr9.sbp`) ; aucune interface graphique (`ui/`) pour l’instant. |
| Identité FabBoard | Figure `gantry` validée (`A-001`), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | `cargo test --workspace` : 18 verts (`3 core`, `2 daemon`, `6 profile`, `1 protocol`, `6 sbp`, incluant les 3 fichiers `.sbp` VCarve réels de l’atelier) ; `cargo clippy --workspace --all-targets -- -D warnings` et `cargo fmt --all -- --check` : 0 erreur ; `fabboard roadmap lint` : conforme. |
| Vérifié | Collecte atelier `M1` complète (`LEVEL 0`, retour nominal SB3 sur Windows 7 confirmé), identification matérielle complète (`PRSS052016I2SCB04414`, PCB `00249`, fw `222`, HSD `AT/MT 1073-070`, platine Z `3.2 mm`, énumération USB macOS `0x10C4:0x83C4`), profil machine rév. 2 (plus que 4 `placeholder`), et compilation `fabsbp-sbp-0.2` des 3 fichiers `.sbp` réels (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`) avec extraction automatique `&PWZorigin` (`StockTop` / `Spoilboard`), `&PWSafeZ`, `&PWMaterial` et `&Tool` le 1er décembre 2026. |
| Non vérifié | Protocole filaire V2xx sur `COM6` et protocole `SpindleControl` sur `COM7` (captures `USBPcap` prévues en `M2` / `R-003`), rôle exact d’`IN5` et d’`OUT4`, vitesses de coupe max atelier et RPM min broche HSD, mouvements, palpage Z motorisé et reprise. Aucune commande active envoyée à la machine. |
| Autorité matérielle | `LEVEL 0 — OFFLINE / PASSIVE ONLY` (voir [docs/SAFETY.md](docs/SAFETY.md)) : aucune commande envoyée au contrôleur, aucun port série/USB ouvert. |

## Points ouverts

- `M1` (`R-002`) attend validation utilisateur (`A-009`) avant autorisation explicite d’entrer en `M2` (`R-003`, `LEVEL 1 — PASSIVE OBSERVATION` via `USBPcap` sur le PC Windows SB3).
- [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) (rév. 2) ne contient plus que 4 champs `placeholder` explicites (`max_cut_feed_xy`, `max_cut_feed_z`, `spindle.min_rpm`, `z_plate.approach_feed_mm_min`) et attend relecture (`A-007`).
- `R-006` (`M5`) est testé automatiquement sur les 3 fichiers `.sbp` réels de l’atelier et attend confirmation opérateur (`A-008`).
- Les commits locaux sur `research/v2xx-protocol` ne sont pas encore poussés vers `origin` (règle post-`M0`).

## À suivre

- À valider / tester : [R-002 — M1](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md) (`A-009`), [R-009 — M7A](roadmap/items/R-009-m7a-profils-machine-et-contrats-de-preparation.md) (`A-007`), [R-006 — M5](roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md) (`A-008`).
- Prochain jalon matériel (après feu vert explicite) : [R-003 — M2](roadmap/items/R-003-m2-observation-passive-des-communications.md) (`USBPcap` passif sur `COM6` et `COM7`).
- Prochain jalon hors ligne déjà spécifié (après feu vert) : [R-027 — M7B](roadmap/items/R-027-m7b-maquette-interactive-et-validation-ux-ui.md) (maquette interactive Svelte 5 / Fab Design System).
