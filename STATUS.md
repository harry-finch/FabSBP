# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`). Jalon prêt à tester (`a-tester`) : `M8` ([R-010](roadmap/items/R-010-m8-moteur-d-execution-sur-faux-materiel.md), moteur d’exécution + générateur de pas V2xx + prévol/soft limits + harnais CLI `fabsbp sim` — `A-018`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), codecs V2xx `COM6` + Modbus RTU `COM7` + lecteur `USBPcap` + faux contrôleur + sonde USB lecture seule `nusb` + **générateur de pas V2xx `stepgen` (`fabsbp-protocol`)**, journal durable NDJSON + planificateur de reprise (`fabsbp-journal`), profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 (`600 × 1200 mm`), compilateur `fabsbp-sbp-0.2` + estimateur `timing`, **moteur d’exécution `M8` + prévol translaté + soft limits (`fabsbp-daemon`)**, CLI (`info`, `profile validate`, `sbp inspect`, `protocol replay`, `probe list`, `probe read-only`, **`sim run`**), maquette `M7B` dans `ui/`. |
| Feuille de route | **10 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, 34 %). 1 `a-tester` (`R-010` / `M8`), 1 `en-cours` (`R-005` / `M4.1`), 15 `specifiee` (`R-023`, `M9.1`–`M17` dont `R-030` vue 3D), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Moteur déterministe `SimulationEngine` assemblant les 5 domaines d’état sans couplage UI, séparation stricte `ACK6` (`ControllerBuffered`) vs `ST50` (`ExecutionConfirmed`), alignement des opcodes multi-octets aux frontières de blocs `192/1024 B`, prévol `work_origin_machine + bounds_mm` et butées logicielles permanentes. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (commit local `M8` non poussé, en attente de validation). |
| Version à essayer | CLI Rust locale (`cargo run -p fabsbp-cli -- sim run tests/fixtures/sbp/atelier/trophee.sbp --override 80 --pause-at 25 --jog-during-pause`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (**33/33 verts**, incluant `stepgen` `±0 pas`, exécution complète de `trophee.sbp`, `tr9.sbp` avec 72 arcs `CG`, `contour-1.sbp` avec panne USB et reprise `GuidedRecovery`, prévol hors plateau `-X`/`+X`, soft limits et rejeu des 8 captures `M2`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Exécution complète hors ligne de `trophee.sbp` (`1 525` blocs, pause + jog + verrou ré-entrée + `14 850 tr/min` Modbus), `tr9.sbp` (`2 944` événements, 72 arcs, refus hors plateau `617,15 mm > 600 mm`) et `contour-1.sbp` (panne USB injectée → `Faulted` → `GuidedRecovery`) le 2 décembre 2026. |
| Non vérifié | Exécution réelle de `fabsbp probe read-only --live-read-only` devant le contrôleur V2xx (`M4.1` / `R-005`, reportée suite blocage d’accès labo), arbitrage formel `M4.2` (`R-023`), encapsulation bureau `M9.1` (`R-011`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (zéro accès USB réel dans `M8` ; sonde `M4.1` `LEVEL 2` prête mais non encore exécutée sur machine). |

## Points ouverts

- **`A-018` (`R-010` / `M8`)** : tester `cargo test --workspace` et les 3 scénarios CLI `fabsbp sim run` sur les `.sbp` atelier.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-010 — M8](roadmap/items/R-010-m8-moteur-d-execution-sur-faux-materiel.md) (`A-018`), puis optionnellement [R-011 — M9.1](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md) (Tauri v2 + démon isolé hors ligne) en attendant le retour au labo.
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`), puis arbitrage formel [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant `M10`/`M11`.
