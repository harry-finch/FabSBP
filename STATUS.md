# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M5` (`R-006`), `M7A` (`R-009`), `M7B` (`R-027`). Jalon prêt à tester (`a-tester`) : `M3.2` ([R-004](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md), codecs V2xx + Modbus RTU, lecteur `USBPcap` et faux contrôleur — `A-014`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), **codecs V2xx `COM6` + Modbus RTU `COM7` + lecteur `USBPcap` + faux contrôleur déterministe avec injection de pannes (`fabsbp-protocol`)**, profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 (`600 × 1200 mm`), compilateur `fabsbp-sbp-0.2`, CLI (`fabsbp info`, `profile validate`, `sbp inspect`, `protocol replay`), maquette `M7B` validée dans `ui/`. |
| Feuille de route | 7 livrés sur 26 (`R-001`, `R-002`, `R-003`, `R-022`, `R-006`, `R-009`, `R-027`, 27 %). 1 `a-tester` (`R-004` / `M3.2`), 1 `specifiee` (`R-023` / `M4.2`), 17 `idee`. |
| Architecture | Frontière stricte `V2xxByteTransport` séparant `ControllerBuffered` (`ACK6`) et `ExecutionConfirmed` (`ST50`), machine d’états pilote explicite (`DriverLifecycleState`), zéro dépendance UI dans le cœur et le démon. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` avec commit local `M3.2` prêt (non poussé, en attente d’accord). |
| Version à essayer | CLI Rust locale (`cargo run -p fabsbp-cli -- protocol replay docs/protocol/collecte-m2/captures/04-sbp-air-nominal.pcapng`) et maquette `M7B` dans `ui/` (`cd ui && npm run dev`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (**22/22 verts**, rejeu complet des 8 captures `M2` = **507/507 blocs `COM6` + 24 trames Modbus RTU `COM7`** vérifiés en `0,03 s`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; UI : `npm run check` & `npm run build` (OK) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Rejeu déterministe pur Rust des 8 captures atelier `M2`, codecs `COM6` + `COM7`, faux contrôleur V2xx (`FakeV2xxController` + `FakeSpindleModbus`, arrêt matériel sur `IN1`/`IN2`/`IN3`, injection de pannes `IN4`/déconnexion/checksum) et CLI `fabsbp protocol replay` le 1er décembre 2026. |
| Non vérifié | Sonde USB lecture seule en direct depuis macOS (`M4.1` / `R-005`, niveau d’autorité 2), arbitrage formel `M4.2` (`R-023`), journal durable (`M6`), ETA (`M7`) et moteur d’exécution (`M8`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (zéro accès USB réel dans `M3.2`). |

## Points ouverts

- **`A-014` (`R-004` / `M3.2`)** : tester `cargo test --workspace` et `fabsbp protocol replay` sur les captures `M2`, puis valider `M3.2` avant de passer à la suite (`M6` journal durable / `M7` ETA hors ligne ou `M4.1` sonde lecture seule macOS `LEVEL 2`).

## À suivre

- À tester : [R-004 — M3.2](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md) (`A-014`).
- Prochains jalons possibles après validation `M3.2` :
  - **Hors ligne (macOS sans machine)** : `R-007` (`M6` journal durable & reprise) et `R-008` (`M7` estimation temps/ETA), puis `R-010` (`M8` moteur d’exécution sur `FakeV2xxController`).
  - **À l’atelier (macOS branché en lecture seule `LEVEL 2`)** : `R-005` (`M4.1` sonde CP210x `0xE0` + `0x80 40` + `COM7` FC `0x03`, zéro mouvement) puis arbitrage formel `R-023` (`M4.2`).
