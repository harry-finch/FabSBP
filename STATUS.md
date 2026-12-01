# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M3.1` (`R-022`), `M5` (`R-006`), `M7A` (`R-009`). Jalons en cours (parallèles, sans conflit) : `M2` ([R-003](roadmap/items/R-003-m2-observation-passive-des-communications.md), kit `USBPcap` prêt via `A-010`) et `M7B` ([R-027](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md), 2 variantes interactives à arbitrer via `A-011`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) : 5 domaines d’état (`fabsbp-core`), démon/IPC (`fabsbp-daemon`, [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), profil machine (`fabsbp-profile`, [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 2), compilateur OpenSBP `fabsbp-sbp-0.2` éprouvé sur 3 fichiers VCarve réels ; kit de capture passive `M2` ([CAPTURE_PROTOCOL.md](docs/protocol/CAPTURE_PROTOCOL.md) + [docs/protocol/collecte-m2/](docs/protocol/collecte-m2/README.md)) ; maquette Svelte 5 / Fab Design System dans `ui/` ([UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md)). |
| Feuille de route | 5 livrés sur 26 (`R-001`, `R-002`, `R-022`, `R-006`, `R-009`, 19 %). 2 `en-cours` (`R-003` / `M2`, `R-027` / `M7B`), 1 `specifiee` (`R-023` / `M4.2`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états, démon isolé ([ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), double liaison USB Silicon Labs CP210x `0x10C4:0x83C4` (`COM6` fw `222` + `COM7` `SpindleControl`), et frontière claire `ui/` hors machine (`LEVEL 0`) sans couplage aux crates Rust. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` synchronisée jusqu’aux validations `M1`/`M5`/`M7A`, plus commit local d’ouverture `M2` + `M7B`. |
| Version à essayer | Maquette interactive `M7B` dans `ui/` (`cd ui && npm run dev`, déclarée dans `roadmap/projet.toml` pour lancement direct depuis FabBoard) et CLI Rust locale (`cargo run -p fabsbp-cli -- …`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (18/18 verts), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; UI : `cd ui && npm run check` (0 erreur, 0 avertissement Svelte/a11y) et `npm run build` (OK) ; `fabboard roadmap lint` & `fabboard doctor .` (0 avertissement). |
| Vérifié | Collecte `M1`, profil rév. 2, compilation VCarve réelle (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`) + fichier témoin en l’air `test-air-m2.sbp` (`broche=0, Z=[10, 20] mm`), et build complet des 2 variantes interactives `M7B` (sombre/clair, FR/EN, `tabular-nums`, garde-fous clavier/`blur`) le 1er décembre 2026. |
| Non vérifié | Captures passives `USBPcap` sur Windows 7 (`COM6` & `COM7` — en attente `A-010`), format filaire V2xx (`M2`–`M4.2`), choix entre Variante A et Variante B (`A-011`), 7 scénarios complets et 4 schémas techniques de `M7B`. |
| Autorité matérielle | `LEVEL 1 — PASSIVE OBSERVATION` autorisé pour `M2` (SB3 seul émetteur sur Windows 7, zéro émission FabSBP) ; maquette `ui/` strictement `LEVEL 0 — OFFLINE`. |

## Points ouverts

- **`A-010` (`R-003` / `M2`)** : réaliser les 5 (+1 optionnelle) captures passives `USBPcap` sous SB3 sur le PC Windows 7 et déposer les `.pcapng` dans `docs/protocol/collecte-m2/captures/` (ignoré par Git).
- **`A-011` (`R-027` / `M7B`)** : ouvrir la maquette `ui/` (`npm run dev`), comparer **Variante A** (Cockpit 3 colonnes) et **Variante B** (Pupitre panoramique + bandeau fixe) en sombre/clair, et choisir la disposition avant la construction des 7 scénarios complets et des 4 schémas techniques.
- Les capacités dépendantes du protocole (position mesurée vs estimée, override d’avance) restent explicitement marquées provisoires jusqu’à l’arbitrage `M4.2` (`R-023`).

## À suivre

- En cours : [R-003 — M2](roadmap/items/R-003-m2-observation-passive-des-communications.md) (`A-010`) et [R-027 — M7B](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md) (`A-011`).
