# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M3.1` (`R-022`), `M5` (`R-006`), `M7A` (`R-009`). Jalon prêt à tester (`a-tester`) : `M7B` ([R-027](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md), maquette complète Variante A — `A-012`). Jalon en cours : `M2` ([R-003](roadmap/items/R-003-m2-observation-passive-des-communications.md), captures `USBPcap` atelier — `A-010`) (01/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust de 7 crates (`Cargo.toml`, `unsafe_code = "forbid"`, zéro dépendance UI) ; profil [shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) rév. 3 corrigé sur le plateau réel **`600 × 1200 mm`** (4 `placeholder`) ; compilateur `fabsbp-sbp-0.2` éprouvé sur 3 fichiers VCarve réels ; kit de capture `M2` ([CAPTURE_PROTOCOL.md](docs/protocol/CAPTURE_PROTOCOL.md) + [collecte-m2/](docs/protocol/collecte-m2/README.md)) ; maquette Svelte 5 complète `M7B` en **Variante A** dans `ui/` ([UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md)). |
| Feuille de route | 5 livrés sur 26 (`R-001`, `R-002`, `R-022`, `R-006`, `R-009`, 19 %). 1 `a-tester` (`R-027` / `M7B`), 1 `en-cours` (`R-003` / `M2`), 1 `specifiee` (`R-023` / `M4.2`), 18 `idee`. |
| Architecture | Séparation stricte des 5 états, démon isolé ([ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md)), double liaison USB Silicon Labs CP210x `0x10C4:0x83C4` (`COM6` fw `222` + `COM7` `SpindleControl`), plateau physique `X=600 × Y=1200 × Z=152,4 mm`, contrat d’états UI→Démon documenté dans [UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` avec commits locaux `M2` + `M7B` prêts (non poussés, en attente d’accord). |
| Version à essayer | Maquette interactive complète `M7B` dans `ui/` (`cd ui && npm run dev`, bouton **Tester** dans FabBoard) et CLI Rust locale (`cargo run -p fabsbp-cli -- …`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust : `cargo test --workspace` (18/18 verts), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo fmt --check` (OK) ; UI : `cd ui && npm run check` (0 erreur, 0 avertissement Svelte/a11y) et `npm run build` (1,00 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Maquette `M7B` complète en Variante A (7 scénarios, 4 schémas techniques, Hairline `gantry`, plateau `600 × 1200 mm`, `Aller aux coordonnées`, `X0/Y0/Z0` séparés avec choix `Brut` vs `Plateau` + blocage discordance, bouton manuel aspiration `OUT5`–`OUT12`), et profil `shopbot-prs-atelier.toml` rév. 3 validé le 1er décembre 2026. |
| Non vérifié | Validation humaine dans le navigateur des 7 scénarios `M7B` (`A-012`), captures passives `USBPcap` atelier (`A-010`) et format filaire V2xx (`M2`–`M4.2`). |
| Autorité matérielle | `LEVEL 1 — PASSIVE OBSERVATION` autorisé pour `M2` (SB3 seul émetteur) ; maquette `ui/` strictement `LEVEL 0 — OFFLINE`. |

## Points ouverts

- **`A-012` (`R-027` / `M7B`)** : essayer les 7 scénarios, les 4 schémas techniques, l’envoi aux coordonnées, le Z0 Brut/Plateau et l’aspiration manuelle dans `ui/` (`npm run dev`), puis valider `M7B`.
- **`A-010` (`R-003` / `M2`)** : réaliser les captures passives `USBPcap` sous SB3 sur Windows 7 et déposer les `.pcapng` dans `docs/protocol/collecte-m2/captures/`.
- Les capacités dépendantes du protocole (position mesurée vs estimée, override d’avance) seront définitivement figées lors de l’arbitrage `M4.2` (`R-023`).

## À suivre

- À tester : [R-027 — M7B](roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md) (`A-012`).
- En cours : [R-003 — M2](roadmap/items/R-003-m2-observation-passive-des-communications.md) (`A-010`).
