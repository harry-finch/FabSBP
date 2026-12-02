# État du projet

**Jalons livrés (16/29 — 100 % du socle hors matériel) : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`), `M9.3` (`R-025`), `M9.4` (`R-030`), `M9A` ([R-012](roadmap/items/R-012-m9a-preparation-guidee-et-sequences-avant-et.md), bandeau de préparation guidée une fois par session en mode `Guidé`, profil verrouillé en mode `Expert`, allumage auto aspiration au démarrage, jog `Continu` souris + clavier homme-mort, bouton `Changement outil` invalidant Z0 seul, éditeur visuel de routines + validation `PROF-010`/`PROF-011`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) dont **`fabsbp-daemon`** (`engine.rs`, `preview.rs`, `profile_store.rs`, `workflow.rs`, `sim_bridge.rs`, IPC Unix `0600`) ; + **application bureau Tauri v2 (`ui/src-tauri/`)** encapsulant le poste de conduite Svelte 5 (`ui/`), la vue 3D WebGL (`ToolpathViewport3D.svelte`), l’inspecteur/assistant profil réservé au mode Expert (`ProfileManager.svelte`, `ProfileWizardModal.svelte`), le bandeau guidé (`WorkflowChecklist.svelte`) et le jog continu clavier/souris (`JogPad.svelte`). |
| Feuille de route | **16 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, `R-011`, `R-024`, `R-025`, `R-030`, `R-012`, 55 %). 1 `en-cours` (`R-005` / `M4.1`), 10 `specifiee` (`R-023`, `M10`–`M17`), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Séquences structurées typées (`pre_job_actions`, `tool_change_actions`, `post_job_actions`, `post_probe_retract`, `park_position_mm`, `tool_change_position_mm`, profil `shopbot-prs-atelier.toml` rév. 6) couplées à `MachineState`, persistance de la confiance physique entre fichiers d’une même session, allumage/arrêt automatique de l’aspiration au cycle job, invalidation Z-seul sur `Changement outil`, validation `PROF-010`/`PROF-011` et journalisation horodatée `fabsbp-journal`. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` synchronisée avec `origin` (`M9A` livré et poussé). |
| Version à essayer | App bureau macOS Tauri v2 (`pkill -f fabsbp-daemon || true; cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**40/40 verts**, dont persistance multi-fichiers, allumage auto aspiration, invalidation Z-seul et `PROF-010`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement) ; CLI `profile validate` (`rev 6`, OK) ; Tauri v2 (`ui/src-tauri`) : `cargo check` (OK) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,45 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Application bureau complète hors ligne validée par l’opérateur (`M9.1`, `M9.2`, `M9.3`, `M9.4`, `M9A`) et **40/40** tests Rust verts le 2 décembre 2026. |
| Non vérifié | Essai réel `M4.1` en lecture seule devant la ShopBot (`A-017`), arbitrage `M4.2` (`R-023`), montée matérielle supervisée `M10`–`M17`. |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (faux contrôleur `FakeV2xxController` + `FakeSpindleModbus` ; zéro écriture USB réelle). |

## Points ouverts

- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- Prochaine porte obligatoire sur matériel réel : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant la montée progressive sur machine (`M10`–`M17`).
- En option hors ligne si le labo reste indisponible : spécifier [R-028](roadmap/items/R-028-palette-de-commandes-cmd-k-et-raccourcis-clavier.md) (palette `⌘K`) ou [R-029](roadmap/items/R-029-origines-travail-memorisees-et-futur-fin-de.md) (origines travail mémorisées + futur fin de course Z).
