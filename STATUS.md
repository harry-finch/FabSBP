# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M3.1` (`R-022`), `M5` (`R-006`), `M7A` (`R-009`), `M7B` (`R-027`). Jalon prêt à valider (`a-tester`) : `M2` ([R-003](roadmap/items/R-003-m2-observation-passive-des-communications.md), spécification empirique complète [V2XX_WIRE_FORMAT.md](docs/protocol/V2XX_WIRE_FORMAT.md) — `A-013`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) ; profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 (`600 × 1200 mm`, 4 `placeholder`) ; compilateur `fabsbp-sbp-0.2` éprouvé sur 3 fichiers VCarve réels ; maquette interactive `M7B` validée dans `ui/` ([UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md)) ; **protocole filaire ShopBot V2xx (fw `222`) intégralement décodé dans [V2XX_WIRE_FORMAT.md](docs/protocol/V2XX_WIRE_FORMAT.md)** + échantillons annotés [m2-annotated-samples.json](docs/protocol/samples/m2-annotated-samples.json). |
| Feuille de route | 6 livrés sur 26 (`R-001`, `R-002`, `R-022`, `R-006`, `R-009`, `R-027`, 23 %). 1 `a-tester` (`R-003` / `M2`), 1 `specifiee` (`R-023` / `M4.2`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états, démon isolé ([ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), protocole V2xx confirmé comme lecteur matériel de flux de pas déterministe sur CP210x `921 600 bps 8N1` avec tampon circulaire 8 emplacements (`ACK6`), compteurs matériels 32 bits `X, Y, Z` et compteur total `tot` exacts à `±0 pas` dans `ST50` (50 octets). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` avec commits locaux de clôture `M2` (non poussés, en attente d’accord). Les 8 captures `.pcapng` brutes restent hors Git dans `docs/protocol/collecte-m2/captures/`. |
| Version à essayer | Maquette interactive `M7B` validée dans `ui/` (`cd ui && npm run dev`) et CLI Rust locale (`cargo run -p fabsbp-cli -- …`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (18/18 verts), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; UI : `cd ui && npm run check && npm run build` (0 erreur, 0 avertissement) ; décodage `M2` : **507/507 sommes de contrôle `COM6` exactes** + **5/5 CRC-16 Modbus RTU `COM7` exacts**, **`±0 pas` d’erreur** sur les 8 captures ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | 8 captures `USBPcap` passives sur Windows 7 / SB3 `3.8.42`, décodage complet **`COM6` V2xx (`921 600 bps 8N1`)** + **`COM7` `SpindleControl` Modbus RTU (`9 600 bps 8N1`, reg `0x0280` écriture RPM / `0x0023` lecture RPM)** + carte exacte `IN1`–`IN4` + arrêt matériel `0x40` + fermeture propre SB3, et retour nominal SB3 confirmé le 1er décembre 2026. |
| Non vérifié | Brochage des entrées secondaires `IN5`–`IN12` (à vérifier en `M4.1` lecture seule) et plancher RPM minimal sécuritaire du variateur VFD (à vérifier avant `M15`). |
| Autorité matérielle | `LEVEL 1 — PASSIVE OBSERVATION` respecté intégralement pendant `M2` (SB3 seul émetteur, zéro octet FabSBP) ; retour au travail hors ligne en attente de validation `M2` (`A-013`). |

## Points ouverts

- **`A-013` (`R-003` / `M2`)** : relire et valider [docs/protocol/V2XX_WIRE_FORMAT.md](docs/protocol/V2XX_WIRE_FORMAT.md) (désormais complet sur `COM6` **et** `COM7` Modbus RTU) avant de passer à la suite (`M3.2` décodeur Rust & faux contrôleur V2xx hors ligne + `M4.1`/`M4.2`).

## À suivre

- À valider : [R-003 — M2](roadmap/items/R-003-m2-observation-passive-des-communications.md) (`A-013`).
- Prochain jalon après validation `M2` : spécification et réalisation de `R-004` (`M3.2` — décodeur de rejeu Rust & faux contrôleur V2xx hors ligne) puis `R-005` (`M4.1` lecture seule sur macOS) et arbitrage formel `R-023` (`M4.2`).
