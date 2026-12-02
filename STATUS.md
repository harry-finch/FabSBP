# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`, assistant 5 étapes + inspecteur TOML + réglages temporaires + défauts atelier Plateau/platine/aspiration poussés à `4e61dc2`), `M9.4` (`R-030`). Jalon prêt à tester (`a-tester`) : `M9A` ([R-012](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md), routines atelier guidées avant tâche / changement d’outil / fin de tâche couplées à `MachineState`, option remontée fin de course Z haut `PROF-010`, journalisation horodatée dans `fabsbp-journal` et éditeur visuel d’étapes structurées — `A-023`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) dont **`fabsbp-daemon`** (`engine.rs`, `preview.rs`, `profile_store.rs`, `workflow.rs`, `sim_bridge.rs`, IPC Unix `0600`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** encapsulant le poste de conduite Svelte 5 (`ui/`), la vue 3D WebGL (`ToolpathViewport3D.svelte`), l’inspecteur/assistant profil (`ProfileManager.svelte`, `ProfileWizardModal.svelte`) et les routines guidées (`WorkflowChecklist.svelte`). |
| Feuille de route | **15 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, `R-011`, `R-024`, `R-025`, `R-030`, 52 %). 1 `a-tester` (`R-012` / `M9A`), 1 `en-cours` (`R-005` / `M4.1`), 10 `specifiee` (`R-023`, `M10`–`M17`), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Séquences structurées typées (`pre_job_actions`, `tool_change_actions`, `post_job_actions`, `post_probe_retract`, `park_position_mm`, `tool_change_position_mm`, zéro script arbitraire) évaluées en direct contre `MachineState`, invalidation Z-seul au changement d’outil préservant XY, validation `PROF-010`/`PROF-011` et journalisation horodatée dans `fabsbp-journal`. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (`origin` à `4e61dc2` après push `M9.3` ; commit local `M9A` en attente de validation). |
| Version à essayer | App bureau macOS Tauri v2 (`pkill -f fabsbp-daemon || true; cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**40/40 verts**, dont `m9a_guided_pre_job_tool_change_invalidation_and_post_job_park_logged` et `rejects_top_z_switch_retract_without_z_switch_and_accepts_when_z_switch_installed`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement) ; CLI `profile validate` (`rev 5`, OK) ; Tauri v2 (`ui/src-tauri`) : `cargo check` (OK) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,16 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Blocage démarrage si séquence avant tâche incomplète ou Z0 en discordance, invalidation Z-seul au changement d’outil préservant XY, dégagement Z + parcage + arrêt aspiration en fin de tâche, refus `PROF-010` sans capteur Z, journal NDJSON horodaté et **40/40** tests Rust verts le 2 décembre 2026. |
| Non vérifié | Test interactif `M9A` par l’utilisateur dans l’app macOS (`A-023`), essai réel `M4.1` devant la ShopBot (`A-017`), arbitrage `M4.2` (`R-023`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (faux contrôleur `FakeV2xxController` + `FakeSpindleModbus` ; zéro écriture USB réelle). |

## Points ouverts

- **`A-023` (`R-012` / `M9A`)** : dérouler un cycle complet avant tâche, changement d’outil (invalidation Z0 seul) et fin de tâche (dégagement + parcage + arrêt aspiration) sur faux matériel, et vérifier l’éditeur de routines dans le profil.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-012 — M9A](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md) (`A-023`) — **dernier jalon applicatif hors matériel !**
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant la montée progressive sur machine (`M10`–`M17`).
