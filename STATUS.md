# État du projet

**Jalons livrés : `M0`–`M13` (`LEVEL 6` validé sur la ShopBot PRS), durcissements `INT-AUDIT-01` à `INT-AUDIT-03`, et retouches ergonomiques du poste de conduite (`R-038`, `R-039`, `R-040`). En attente de vérification (`a-tester`) : qualité de trajectoire `R-032`–`R-035`, confirmations opérateur `R-041`, repères XY mémorisés `R-029` (`A-034`), campagne de reprise sans coupe `M14` / `R-018` (`A-033`) et qualification broche/sorties `M15` / `R-019` (`A-035`, `LEVEL 7` strictement verrouillé par défaut jusqu’après `M14`) (06/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`) avec pilote persistant macOS `nusb` CP210x (`LEVEL 2`–`6`, jog/GoTo/homing XY/double palpage Z/exécution `.sbp` à vide avec interpolation sous-pas `0x03`/`0x05` et chaînage continu dans `fabsbp-protocol` + `fabsbp-daemon`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** Svelte 5 (`ui/`). |
| Feuille de route | **26 éléments livrés sur 40** (65 %), **8 en attente de vérification (`a-tester`)** (`R-032` à `R-035`, `R-041`, `R-029`, `R-018` / `M14`, `R-019` / `M15`), 4 `specifiee` (`M16`–`M17`, `R-036`, `R-037`), 2 `idee` (`R-028`, `R-031`). [Détail dans la feuille de route](ROADMAP.md) |
| Architecture | [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI) et [ADR-0002](docs/adr/ADR-0002-strategie-controleur-v2xx.md) (**Issue A validée** : pilotage direct V2xx + `SpindleControl` via `nusb` CP210x espace utilisateur sans pilote noyau). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol`. |
| Version à essayer | Application bureau macOS Tauri v2 (`cd ui && npm run tauri dev`) pilotant directement la ShopBot PRS en `LEVEL 5` (manuel & capteurs) et `LEVEL 6` (exécution `.sbp` à vide déverrouillable, `OUT == 0x00`). |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg`, couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Passe locale du 6 décembre 2026 : **120/120 tests Rust** verts (dont les 4 tests IPC sur socket Unix, `m14_recovery_preparation`, `m15_spindle_offline` — 17 scénarios bout-en-bout sur faux transport `V2xxByteLink`, `m15_daemon_outputs` — 3 scénarios démon/L7, et `r029_work_origin_presets` — 4 scénarios de persistance/migration), **15/15 tests du poste Svelte** (`ui/tests/cockpit.test.mjs`, couvrant confirmations, reprise `M14`, repères XY `R-029`, verrouillage/déverrouillage `LEVEL 7`, corrections d’audit `AUD-001`–`AUD-009` et passes de contre-vérification), `cargo fmt --check`, `clippy -D warnings`, vérification Tauri (`ui/src-tauri`), `svelte-check` (`0` erreur / `0` avertissement) et build Vite verts. [Procédure et témoins V2xx](docs/TESTING.md) |
| Vérifié | Toute la chaîne d’exécution automatique `.sbp` à vide depuis macOS sans pilote noyau (`M4.1` → `M13`, `LEVEL 6`) le 3 décembre 2026. |
| Non vérifié | Modes de contour et reprise en cours de contour sur la ShopBot avec les changements du 4 décembre. Reprise réelle après incident/interruption sans coupe (`M14` / `R-018`), qualification broche/sorties (`M15`, `LEVEL 7`), premier usinage MDF (`M16`–`M17`, `LEVEL 8`), retour nominal Windows SB3 en fin de séance. |
| Autorité matérielle | `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`M13` validé avec `OUT == 0x00` ; passage à `LEVEL 7` broche/sorties conditionné à `M14` puis accord explicite pour `M15` / `R-019`). |

## Points ouverts

- **Prochaine étape (`R-018` / `M14`)** : `LEVEL 6` — validation sur machine réelle (sans coupe, broche OFF) des scénarios de reprise (pause + jog manuel + ré-entrée — à activer explicitement en `M14`, arrêt/redémarrage UI, déconnexion USB / perte de confiance physique → reprise guidée depuis le journal durable piloté par le worker), ainsi que la mesure atelier du délai d’arrêt physique sur expiration du bail jog continu et de la distance d’arrêt Z.
- **Distribution post-`M17`** : empaquetage autonome du démon (`externalBin`) dans le bundle macOS `.app` et suivi des 5 avis RustSec de non-maintenance `unic-*` (dépendances transitives Tauri v2, absentes du cœur Rust headless).
- **Fin de séance atelier** : confirmer le retour nominal sous Windows SB3 au rebranchement des câbles USB.

## À suivre

- [R-018 — M14](roadmap/items/R-018-m14-validation-de-la-reprise-sans-usinage.md) (validation reprise sans coupe), puis [R-019 — M15](roadmap/items/R-019-m15-integration-de-la-broche-et-des-sorties.md) (`LEVEL 7` : broche HSD & sorties).
