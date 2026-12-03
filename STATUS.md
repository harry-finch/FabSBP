# État du projet

**Jalons livrés (22/29 — 76 %) : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M4.1` (`R-005`), `M4.2` (`R-023` / `ADR-0002` Issue A), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`), `M9.4` (`R-030`), `M9A` (`R-012`), `M10` (`R-014`), `M11` (`R-015`), `M12.1` (`R-016`), et `M12.2` ([R-026](roadmap/items/R-026-m12-2-referencement-machine-et-palpage-z.md), `LEVEL 5` validé en direct depuis l’app bureau macOS sur la ShopBot PRS : référencement XY double passe `IN2`/`IN3` avec répétabilité, double palpage Z motorisé sur platine `3,2 mm` `IN1` avec arrêt matériel `0x40` et garde plateau anti-plongée, `Z0` manuel ancré sur `0x81`, capteurs temps réel en mode Expert, `OUT = 0x00`) (03/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`) avec pilote persistant macOS `nusb` CP210x (`LEVEL 2`–`5`, jog/GoTo/homing XY/double palpage Z dans `fabsbp-protocol` + `fabsbp-daemon`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** Svelte 5 (`ui/`). |
| Feuille de route | **22 livrés sur 29** (`R-001`–`R-012`, `R-014`–`R-016`, `R-022`–`R-027`, `R-030`, 76 %). 5 `specifiee` (`M13`–`M17`), 2 `idee` (`R-028`, `R-029`). |
| Architecture | [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) (**Issue A validée** : pilotage direct V2xx + `SpindleControl` via `nusb` CP210x espace utilisateur sans pilote noyau). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol`. |
| Version à essayer | Application bureau macOS Tauri v2 (`cd ui && npm run tauri dev`) pilotant directement la ShopBot PRS en mode `LEVEL 5` (jog fluide jusqu’à `85 mm/s`, `GoTo`, zéros manuels, référencement XY `IN2`/`IN3` et double palpage Z `IN1`, `OUT = 0x00`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Essais matériels réels validés le `2026-12-03` : `M4.1` (`LEVEL 2`), `M10` (`LEVEL 3`), `M11` (`LEVEL 4`, 9/9 `±0 pas`), `M12.1` (`LEVEL 5` jog/GoTo/zéros), **`M12.2` (`LEVEL 5` référencement XY `IN2`/`IN3` + double palpage Z sur platine `3,2 mm` `IN1` + garde plateau Z, `OUT=0x00`)** ; Rust cœur `43/43` verts (`clippy -D warnings` 0 avertissement), Svelte `0` erreur/avertissement ; `fabboard roadmap lint` & `fabboard doctor .` conformes. |
| Vérifié | Toute la chaîne de préparation machine réelle depuis macOS sans pilote noyau (`M4.1` → `M12.2`, `LEVEL 5`) le 3 décembre 2026. |
| Non vérifié | Exécution automatique `.sbp` à vide sans broche (`M13` / `R-017`, `LEVEL 6`), reprise sans coupe (`M14`), qualification broche/sorties (`M15`, `LEVEL 7`), premier usinage (`M16`–`M17`, `LEVEL 8`), retour nominal Windows SB3 en fin de séance. |
| Autorité matérielle | `LEVEL 5 — MANUAL MOTION` (`M12.1` et `M12.2` validés ; passage à `LEVEL 6` conditionné à l’accord explicite pour `M13` / `R-017`). |

## Points ouverts

- **Prochaine étape (`R-017` / `M13`)** : `LEVEL 6 — AUTOMATED NON-CUTTING JOB` — exécution réelle à vide d’un petit `.sbp` compilé sur la ShopBot PRS sans broche (`OUT == 0x00`), avec télémétrie en direct, pause, reprise, abandon et vérification de l’exactitude de position (`±0 pas`).
- **Fin de séance atelier** : confirmer le retour nominal sous Windows SB3 au rebranchement des câbles USB.

## À suivre

- [R-017 — M13](roadmap/items/R-017-m13-execution-automatique-sans-usinage.md) (`LEVEL 6` : exécution `.sbp` à vide sans broche), puis [R-018 — M14](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md) (validation reprise sans coupe).
