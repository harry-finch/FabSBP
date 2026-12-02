# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.4` (`R-030`, vue 3D WebGL validée et poussée à `c4c15fb`). Jalon prêt à tester (`a-tester`) : `M9.3` ([R-025](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md), assistant initial en 5 étapes + inspecteur quotidien `MachineProfile` TOML versionné via `fabsbp-daemon` + surcharge ponctuelle `JobSetupOverride` sans altérer le profil de base — `A-022`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) dont **`fabsbp-daemon`** (`engine.rs`, `preview.rs`, `profile_store.rs`, `sim_bridge.rs`, IPC Unix `0600`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** encapsulant le poste de conduite Svelte 5 (`ui/`), la vue 3D WebGL paresseuse (`ToolpathViewport3D.svelte`), l’inspecteur (`ProfileManager.svelte`) et l’assistant initial (`ProfileWizardModal.svelte`). |
| Feuille de route | **14 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, `R-011`, `R-024`, `R-030`, 48 %). 1 `a-tester` (`R-025` / `M9.3`), 1 `en-cours` (`R-005` / `M4.1`), 11 `specifiee` (`R-023`, `M9A`, `M10`–`M17`), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Gestion complète des profils TOML dans `fabsbp-daemon` (`profile_store.rs` : listage, validation `fabsbp-profile`, sauvegarde atomique incrémentant `revision`, refus structuré `PROF-001`..`PROF-009` et séparation stricte entre profil de base et `JobSetupOverride`), exposée dans `AppBar` (chip profil), `TrustStrip` (résumé permanent `JobSetupState` + badge `Surcharge job`) et `ProfileManager` / `ProfileWizardModal`. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (`origin` à `c4c15fb` après push `M9.2` + `M9.4` ; commit local `M9.3` en attente de validation). |
| Version à essayer | App bureau macOS Tauri v2 (`pkill -f fabsbp-daemon || true; cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**38/38 verts**, dont création/reload/refus `PROF-003`/`PROF-008`/incrément révision et non-mutation disque sur `JobSetupOverride`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement) ; CLI `profile validate` (OK) ; Tauri v2 (`ui/src-tauri`) : `cargo check` (OK) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,14 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Persistance TOML atomique, validation `PROF-001`..`PROF-009` côté démon, non-mutation du profil de base par `JobSetupOverride`, assistant 5 étapes + inspecteur + résumé permanent `JobSetupState` et **38/38** tests Rust verts le 2 décembre 2026. |
| Non vérifié | Test interactif `M9.3` par l’utilisateur dans l’app macOS (`A-022`), essai réel `M4.1` devant la ShopBot (`A-017`), arbitrage `M4.2` (`R-023`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (faux contrôleur `FakeV2xxController` + `FakeSpindleModbus` ; zéro écriture USB réelle). |

## Points ouverts

- **`A-022` (`R-025` / `M9.3`)** : tester l’inspecteur de profil (`shopbot-prs-atelier.toml`), les refus d’erreurs (`PROF-003` / `PROF-008`), la création d’un profil via l’assistant 5 étapes et la surcharge ponctuelle de tâche (`JobSetupOverride`) dans l’app bureau macOS.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-025 — M9.3](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md) (`A-022`), puis [R-012 — M9A](roadmap/items/R-012-m9a-routines-atelier-integrees-et-profil.md) (routines atelier guidées : palpage Z + remontée fin de course, aspiration, changement d’outil).
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant `M10`/`M11`.
