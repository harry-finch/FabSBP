# État du projet

**Jalons livrés (20/29 — 69 %) : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M4.1` (`R-005`), `M4.2` (`R-023` / `ADR-0002` Issue A approuvée), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`), `M9.4` (`R-030`), `M9A` (`R-012`), `M10` ([R-014](roadmap/items/R-014-m10-premiers-essais-reels-sans-mouvement.md), `LEVEL 3` validé sur matériel réel : `0xF9`, `0x81` `[72,72,90]` + restauration exacte `[0,0,0]`, tenue `0xE0` `1,06 ms` moy., `OUT=0x00`), et `M11` ([R-015](roadmap/items/R-015-m11-premier-mouvement-d-axe-contraint.md), `LEVEL 4` validé sur matériel réel : 9/9 mouvements bornés mono-axes `X`/`Y`/`Z` `±1..5 mm` à `5 mm/s` + arrêt contrôlé `0x78` mi-course exacts à `±0 pas`, `OUT=0x00`) (03/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) avec pilote natif macOS `nusb` CP210x (`LEVEL 2`/`3`/`4` dans `fabsbp-protocol`) et **`fabsbp-daemon`** ; + **application bureau Tauri v2 (`ui/src-tauri/`)** Svelte 5 (`ui/`). |
| Feuille de route | **20 livrés sur 29** (`R-001`–`R-012`, `R-014`, `R-015`, `R-022`–`R-025`, `R-027`, `R-030`, 69 %). 7 `specifiee` (`M12.1`–`M17`), 2 `idee` (`R-028`, `R-029`). |
| Architecture | [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) (**Issue A validée** : pilotage direct V2xx + `SpindleControl` via `nusb` CP210x espace utilisateur sans pilote noyau, séparation stricte `ACK6` vs `ST50`, reprise guidée obligatoire sur perte de confiance physique). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol`. |
| Version à essayer | Harnais CLI validés sur ShopBot réelle (`probe list`, `probe read-only`, `probe non-motion`, `probe constrained-motion`) + app bureau Tauri v2 hors ligne. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Essais matériels réels validés le `2026-12-03` : `M4.1` (`LEVEL 2`), `M10` (`LEVEL 3` : `0xF9`, `0x81` exact + restore, `1,06 ms` RTT), `M11` (`LEVEL 4` : `X ±1/±5 mm`, `Y ±5 mm`, `Z +5/-5 mm` montée d’abord, arrêt contrôlé `0x78` mi-course `+2,840 mm` et retour `0`, **9/9 PASS exacts `±0 pas`**, `OUT=0x00`) ; Rust cœur `42/42` verts (`clippy -D warnings` 0 avertissement), Svelte `0` erreur/avertissement ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Pilotage direct macOS → ShopBot V2xx sans pilote noyau jusqu’au mouvement mono-axe borné `LEVEL 4` (`M4.1`, `M4.2`, `M10`, `M11`) le 3 décembre 2026. |
| Non vérifié | Jogging manuel & zéros depuis l’application bureau (`M12.1` / `R-016`, `LEVEL 5`), référencement XY & palpage Z motorisé (`M12.2` / `R-026`), exécution `.sbp` à vide (`M13`), reprise (`M14`), qualification broche/sorties (`M15`), usinage (`M16`–`M17`). Retour nominal Windows SB3 à confirmer à l’issue de la session atelier en cours. |
| Autorité matérielle | `LEVEL 4 — CONSTRAINED MOTION` (`M11` validé ; passage à `LEVEL 5 — MANUAL MOTION` conditionné à l’accord explicite pour `M12.1` / `R-016`). |

## Points ouverts

- **Préparation de `M12.1` (`R-016`)** : brancher le pilote V2xx réel (`nusb`) dans `fabsbp-daemon` (`LEVEL 5 — MANUAL MOTION`) pour activer depuis l’application bureau macOS le jogging manuel borné (incrémental + continu avec arrêt `0x78` immédiat), `GoToCoordinates` (avec `SafeZ` et soft limits) et la pose manuelle séparée de `X0`, `Y0` et `Z0` (toujours `OUT == 0x00`).
- **Fin de séance atelier** : confirmer le retour nominal sous Windows SB3 au rebranchement des câbles USB.

## À suivre

- [R-016 — M12.1](roadmap/items/R-016-m12-deplacements-manuels-et-fondations-des-zeros.md) (`LEVEL 5 — MANUAL MOTION` dans l’application bureau macOS) puis [R-026 — M12.2](roadmap/items/R-026-m12-2-referencement-machine-et-palpage-z.md) (référencement XY sur `IN2`/`IN3` et palpage Z sur platine `IN1`).
