# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M4.1` (`R-005`), `M4.2` (`R-023` / `ADR-0002` Issue A), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`), `M9.4` (`R-030`), `M9A` (`R-012`), `M10` (`R-014`), `M11` (`R-015`), `M12.1` (`R-016`), `M12.2` (`R-026`), et `M13` ([R-017](roadmap/items/R-017-m13-execution-automatique-sans-usinage.md), `LEVEL 6` validé en direct sur la ShopBot PRS), suivis des durcissements `INT-AUDIT-01` à `INT-AUDIT-03` (Stop unique sans ping bloquant ni double déclenchement, suivi indépendant X0/Y0, écrivains journal par exécution + empreinte SHA-256 du profil, priorité d’incident `ControllerLost`/`Aborted` au rejeu, écran de reprise aligné sur le schéma Rust, overlay live lié au plan chargé, plafonds profil respectés après override et sur `SafeZ`, ETA `O(1)` partagée sim/live, IPC v2, CI) (03/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`) avec pilote persistant macOS `nusb` CP210x (`LEVEL 2`–`6`, jog/GoTo/homing XY/double palpage Z/exécution `.sbp` à vide avec interpolation sous-pas `0x03`/`0x05` et chaînage continu dans `fabsbp-protocol` + `fabsbp-daemon`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** Svelte 5 (`ui/`). |
| Feuille de route | **23 éléments livrés sur 39** (59 %). Les 10 spécifications validées couvrent M14 à M17 et les six fiches de qualité d’usinage (`R-032` à `R-037`). Six idées sont inscrites, dont trois retouches ergonomiques du poste de conduite (`R-038` à `R-040`). [Détail dans la feuille de route](ROADMAP.md) |
| Architecture | [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) (**Issue A validée** : pilotage direct V2xx + `SpindleControl` via `nusb` CP210x espace utilisateur sans pilote noyau). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol`. |
| Version à essayer | Application bureau macOS Tauri v2 (`cd ui && npm run tauri dev`) pilotant directement la ShopBot PRS en `LEVEL 5` (manuel & capteurs) et `LEVEL 6` (exécution `.sbp` à vide déverrouillable, `OUT == 0x00`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Essais matériels réels validés le `2026-12-03` : `M4.1` (`LEVEL 2`), `M10` (`LEVEL 3`), `M11` (`LEVEL 4`, 9/9 `±0 pas`), `M12.1` (`LEVEL 5` jog/GoTo/zéros), `M12.2` (`LEVEL 5` homing XY `IN2`/`IN3` + double palpage Z `IN1`), **`M13` (`LEVEL 6` exécution `.sbp` à vide `test-air-m2.sbp` & `trophee.sbp`, cercles fluides `0x03`/`0x05`, `Feed override`, `Pause/Reprendre`, `Stop/Abandon`, vue 3D live, `OUT == 0x00`)** ; Rust cœur `75/75` verts (`clippy -D warnings` 0 avertissement, `ui/src-tauri` vérifié), Svelte `0` erreur/avertissement + `npm run build` vert ; `.github/workflows/ci.yml` en place ; `fabboard roadmap lint` & `fabboard doctor .` conformes. |
| Vérifié | Toute la chaîne d’exécution automatique `.sbp` à vide depuis macOS sans pilote noyau (`M4.1` → `M13`, `LEVEL 6`) le 3 décembre 2026. |
| Non vérifié | Reprise réelle après incident/interruption sans coupe (`M14` / `R-018`), qualification broche/sorties (`M15`, `LEVEL 7`), premier usinage MDF (`M16`–`M17`, `LEVEL 8`), retour nominal Windows SB3 en fin de séance. |
| Autorité matérielle | `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`M13` validé avec `OUT == 0x00` ; passage à `LEVEL 7` broche/sorties conditionné à `M14` puis accord explicite pour `M15` / `R-019`). |

## Points ouverts

- **Prochaine étape (`R-018` / `M14`)** : `LEVEL 6` — validation sur machine réelle (sans coupe, broche OFF) des scénarios de reprise (pause + jog manuel + ré-entrée — à activer explicitement en `M14`, arrêt/redémarrage UI, déconnexion USB / perte de confiance physique → reprise guidée depuis le journal durable piloté par le worker), ainsi que la mesure atelier du délai d’arrêt physique sur expiration du bail jog continu et de la distance d’arrêt Z.
- **Distribution post-`M17`** : empaquetage autonome du démon (`externalBin`) dans le bundle macOS `.app` et suivi des 5 avis RustSec de non-maintenance `unic-*` (dépendances transitives Tauri v2, absentes du cœur Rust headless).
- **Fin de séance atelier** : confirmer le retour nominal sous Windows SB3 au rebranchement des câbles USB.

## À suivre

- [R-018 — M14](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md) (validation reprise sans coupe), puis [R-019 — M15](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md) (`LEVEL 7` : broche HSD & sorties).
