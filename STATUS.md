# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M7A` (`R-009`), `M7B` (`R-027`). Jalons prêts à tester (`a-tester`) : `M6` ([R-007](roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md), journal durable & reprise sûre — `A-015`) et `M7` ([R-008](roadmap/items/R-008-m7-estimation-du-temps-et-chronologie.md), estimation temps/ETA & chronologie — `A-016`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` prête pour l’essai atelier — `A-017`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), codecs V2xx `COM6` + Modbus RTU `COM7` + lecteur `USBPcap` + faux contrôleur + **sonde USB lecture seule `nusb` (`fabsbp-protocol`)**, **journal durable NDJSON + planificateur de reprise (`fabsbp-journal`)**, profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 (`600 × 1200 mm`), compilateur `fabsbp-sbp-0.2` + **estimateur de durée/ETA/chronologie (`timing`)**, CLI (`info`, `profile validate`, `sbp inspect`, `protocol replay`, **`probe list`**, **`probe read-only`**), maquette `M7B` validée dans `ui/`. |
| Feuille de route | 8 livrés sur 29 (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-009`, `R-027`, 28 %). 2 `a-tester` (`R-007` / `M6`, `R-008` / `M7`), 1 `en-cours` (`R-005` / `M4.1`), 16 `specifiee` (`R-023`, `M8` à `M17` dont `R-030` vue 3D), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Séparation stricte `ControllerBuffered` (`ACK6`) vs `ExecutionConfirmed` (`ST50`), journal append-only NDJSON résistant aux lignes tronquées (`docs/recovery/RECOVERY_MODEL.md`), chronologie issue du plan compilé (jamais des lignes `.sbp`), sonde `M4.1` incapable par construction d’émettre une écriture. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` synchronisée sur `origin` (`M6` + `M7` + préparation `M4.1` + spécifications `M8`–`M17`). |
| Version à essayer | CLI Rust locale (`cargo run -p fabsbp-cli -- sbp inspect tests/fixtures/sbp/atelier/contour-1.sbp`, `cargo run -p fabsbp-cli -- probe list`, et à l’atelier `probe read-only --live-read-only`) + maquette `M7B` (`cd ui && npm run dev`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (**28/28 verts**, incluant journal/reprise `M6`, timing/ETA `M7`, rejeu des 8 captures `M2` = `507/507` blocs `COM6` + `24` trames Modbus `COM7`, garde `LEVEL 0` et classification série `M4.1`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Journal durable NDJSON + reprise guidée (`M6`), chronologie & durées réelles sur `contour-1.sbp` (`04:26`), `tr9.sbp` (`05:34`), `trophee.sbp` (`01:58`) (`M7`), énumération USB passive macOS `probe list` (`LEVEL 0`) et refus fermé `probe read-only` sans `--live-read-only` le 1er décembre 2026. |
| Non vérifié | Exécution réelle de `fabsbp probe read-only --live-read-only` devant le contrôleur V2xx et `SpindleControl` (`M4.1` / `R-005`, prévue demain matin par l’opérateur), arbitrage formel `M4.2` (`R-023`), moteur d’exécution `M8` (`R-010`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` par défaut ; `LEVEL 2 — READ-ONLY LIVE` uniquement via `--live-read-only` dans `fabsbp probe read-only` (non encore exécuté sur machine réelle). |

## Points ouverts

- **`A-015` (`R-007` / `M6`)** : valider le journal durable et le modèle de reprise ([docs/recovery/RECOVERY_MODEL.md](docs/recovery/RECOVERY_MODEL.md)).
- **`A-016` (`R-008` / `M7`)** : valider les estimations de durée/ETA et la chronologie sur les `.sbp` atelier.
- **`A-017` (`R-005` / `M4.1`)** : exécuter demain matin l’essai atelier lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md) et retourner la sortie terminal.

## À suivre

- À tester hors ligne : [R-007 — M6](roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md) (`A-015`) et [R-008 — M7](roadmap/items/R-008-m7-estimation-du-temps-et-chronologie.md) (`A-016`).
- Essai atelier demain matin : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`), suivi de l’arbitrage formel [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) puis du moteur d’exécution hors ligne `R-010` (`M8`).
