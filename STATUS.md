# État du projet

**Jalons livrés (17/29 — 59 %) : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), essai macOS lecture seule `LEVEL 2` validé en direct le `2026-12-03` : `103/103` `PollStatus`, `fw=222`, `IN1` platine Z & `IN4` Stop confirmés en direct, `SpindleControl` `12 007 tr/min` lu en direct, zéro mouvement, retour SB3 OK), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`), `M9.4` (`R-030`), `M9A` (`R-012`). Porte d’arbitrage prête à valider (`a-tester`) : `M4.2` ([R-023](roadmap/items/R-023-m4-2-porte-de-viabilite-v2xx-et-arbitrage-d.md), bilan [V2XX_VIABILITY_ASSESSMENT.md](docs/protocol/V2XX_VIABILITY_ASSESSMENT.md) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) recommandant l’Issue A — `A-024`) (03/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) dont le pilote CP210x natif macOS `nusb` (`fabsbp-protocol`) et **`fabsbp-daemon`** ; + **application bureau Tauri v2 (`ui/src-tauri/`)** Svelte 5 (`ui/`). |
| Feuille de route | **17 livrés sur 29** (`R-001`–`R-012`, `R-022`, `R-024`, `R-025`, `R-027`, `R-030`, 59 %). 1 `a-tester` (`R-023` / `M4.2`), 9 `specifiee` (`M10`–`M17`), 2 `idee` (`R-028`, `R-029`). |
| Architecture | [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) (Issue A : pilotage direct V2xx via `nusb` CP210x espace utilisateur sans pilote noyau, séparation stricte `ACK6` vs `ST50`, reprise guidée obligatoire sur perte de confiance physique). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (commit local `M4.1` + `M4.2` en attente de validation). |
| Version à essayer | Sonde CLI `LEVEL 2` validée sur ShopBot réelle (`cargo run -p fabsbp-cli -- probe list` / `probe read-only --live-read-only`) + app bureau Tauri v2 hors ligne. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Essai matériel réel `M4.1` (`2026-12-03`) : `103/103` `ST50`, `3/3` `ReadIdentity64`, basculements `IN1` (`0x1F↔0x0F`) et `IN4` (`0x1F↔0x9F`), `SpindleControl` `12 007 tr/min`, retour nominal Windows SB3 confirmé ; Rust cœur `40/40` verts, Svelte `0` erreur/avertissement ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Connexion directe macOS → ShopBot V2xx + `SpindleControl` sans pilote noyau (`M4.1`), bilan contradictoire `M4.2` et `ADR-0002` le 3 décembre 2026. |
| Non vérifié | Validation opérateur de `ADR-0002` (`A-024`), puis essais supervisés `M10` (`LEVEL 3` écritures sans mouvement) et `M11` (`LEVEL 4` premier mouvement contraint `1–5 mm`). |
| Autorité matérielle | `LEVEL 2 — READ-ONLY LIVE` (passage à `LEVEL 3` conditionné à la validation explicite de `M4.2` / `A-024`). |

## Points ouverts

- **`A-024` (`R-023` / `M4.2`)** : valider l’Issue A dans [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) et autoriser l’enchaînement immédiat vers **`M10` (`LEVEL 3`)** puis **`M11` (`LEVEL 4`)**.

## À suivre

- Après accord explicite sur `M4.2` (`A-024`) : [R-014 — M10](roadmap/items/R-014-m10-premiers-essais-reels-sans-mouvement.md) (`LEVEL 3` : `0xF9`, `0x81` + restauration, `COM7` RPM broche coupée + restauration) puis [R-015 — M11](roadmap/items/R-015-m11-premier-mouvement-d-axe-contraint.md) (`LEVEL 4` : premier mouvement lent `1–5 mm` à `≤ 10 mm/s` sur X, Y et Z séparément).
