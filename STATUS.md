# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M3.1` (`R-022`), `M5` (`R-006`), `M7A` (`R-009`), `M7B` (`R-027`). Jalon actif : `M2` ([R-003](roadmap/items/R-003-m2-observation-passive-des-communications.md), captures passives `USBPcap` atelier — `A-010`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) ; profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 (`600 × 1200 mm`, 4 `placeholder`) ; compilateur `fabsbp-sbp-0.2` éprouvé sur 3 fichiers VCarve réels ; maquette interactive `M7B` validée dans `ui/` ([UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md)) ; kit de capture passive `M2` ([CAPTURE_PROTOCOL.md](docs/protocol/CAPTURE_PROTOCOL.md) + [collecte-m2/](docs/protocol/collecte-m2/README.md)). |
| Feuille de route | 6 livrés sur 26 (`R-001`, `R-002`, `R-022`, `R-006`, `R-009`, `R-027`, 23 %). 1 `en-cours` (`R-003` / `M2`), 1 `specifiee` (`R-023` / `M4.2`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états, démon isolé ([ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), double liaison USB Silicon Labs CP210x `0x10C4:0x83C4` (`COM6` fw `222` + `COM7` `SpindleControl`), plateau physique `X=600 × Y=1200 × Z=152,4 mm`, contrat d’états UI→Démon validé dans [UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` synchronisée avec `origin`. |
| Version à essayer | Maquette interactive `M7B` validée dans `ui/` (`cd ui && npm run dev`, bouton **Tester** dans FabBoard) et CLI Rust locale (`cargo run -p fabsbp-cli -- …`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (18/18 verts), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; UI : `cd ui && npm run check` (0 erreur, 0 avertissement Svelte/a11y) et `npm run build` (OK) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Collecte `M1`, profil rév. 3 (`600 × 1200 mm`), compilation VCarve réelle (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`), fichier témoin en l’air `test-air-m2.sbp`, et validation utilisateur complète de la maquette `M7B` (Variante A, 7 scénarios, 4 schémas techniques) le 1er décembre 2026. |
| Non vérifié | Captures passives `USBPcap` atelier (`A-010`), format filaire V2xx (`M2`–`M4.2`), rejeu protocole et moteur d’exécution (`M3.2`, `M6`–`M8`, `M9`+). |
| Autorité matérielle | `LEVEL 1 — PASSIVE OBSERVATION` autorisé pour `M2` (SB3 seul émetteur sur Windows 7, zéro émission FabSBP). |

## Points ouverts

- **`A-010` (`R-003` / `M2`)** : réaliser les captures passives `USBPcap` sous SB3 sur le PC Windows 7 et déposer les `.pcapng` dans `docs/protocol/collecte-m2/captures/` (ignoré par Git) avec le journal rempli.
- Les capacités dépendantes du protocole (position mesurée vs estimée, surcharge d’avance live) seront verrouillées lors de l’arbitrage `M4.2` (`R-023`).

## À suivre

- En cours : [R-003 — M2](roadmap/items/R-003-m2-observation-passive-des-communications.md) (`A-010`).
