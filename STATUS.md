# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`). Jalon prêt à tester (`a-tester`) : `M9.2` ([R-024](roadmap/items/R-024-m9-2-poste-de-conduite-apercu-trajectoire-et.md), poste de conduite branché au moteur `M8`, ouverture native `.sbp`, aperçu réel `600 × 1200 mm` avec surlignage hors plateau, ETA live, pause/jog/ré-entrée et diagnostics/pannes — `A-020`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI) dont le binaire **`fabsbp-daemon`** hébergeant le moteur `M8`, l’extracteur 2D/3D **`preview.rs`**, le pont **`sim_bridge.rs`** et le serveur IPC Unix `0600` ; + **application bureau Tauri v2 (`ui/src-tauri/` + `tauri-plugin-dialog`)** encapsulant le poste de conduite Svelte 5 (`ui/`). |
| Feuille de route | **12 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, `R-011`, 41 %). 1 `a-tester` (`R-024` / `M9.2`), 1 `en-cours` (`R-005` / `M4.1`), 13 `specifiee` (`R-023`, `R-030` vue 3D, `M9.3`–`M17`), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Poste de conduite Svelte 5 synchronisé au snapshot autoritaire du démon isolé (`DaemonSnapshot`), géométrie réelle compilée (`JobPreviewDto` prêt pour 2D et 3D `M9.4`), surlignage rouge immédiat des segments hors plateau `600 × 1200 mm`, séparation durée prévue vs ETA ajustée, et panneaux Diagnostics/Expert + injection de pannes reliés à `RecoveryPlan` (`M6`). |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (commit local `M9.2` non poussé, en attente de validation). |
| Version à essayer | App bureau macOS Tauri v2 (`pkill -f fabsbp-daemon || true; cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**35/35 verts**, dont chargement IPC `tr9.sbp` > 2 000 segments, refus hors plateau, exécution live et survie socket Unix `0600`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement) ; Tauri v2 (`ui/src-tauri`) : `cargo clippy --all-targets -- -D warnings` & `cargo build` (OK, `tauri-plugin-dialog 2.7.3`) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,04 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Chargement IPC `.sbp` réels, extraction 2D/3D `JobPreviewDto`, détection hors plateau `work_origin_machine + bounds_mm`, synchronisation `DaemonSnapshot` sur socket Unix `0600` (encodage adjacent `serde`), build Tauri v2 + dialog et `svelte-check` 0 avertissement le 2 décembre 2026. |
| Non vérifié | Test visuel interactif `M9.2` par l’utilisateur dans l’app macOS (`A-020`), essai réel `M4.1` devant la ShopBot (`A-017`), arbitrage `M4.2` (`R-023`), vue 3D `M9.4` (`R-030`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (faux contrôleur `FakeV2xxController` + `FakeSpindleModbus` ; zéro écriture USB réelle). |

## Points ouverts

- **`A-020` (`R-024` / `M9.2`)** : tester dans l’app bureau macOS le chargement natif des `.sbp` atelier, le surlignage rouge hors plateau, l’exécution simulée + override + pause/jog/ré-entrée, et la panne USB/IN4 → `RecoveryPlan`.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-024 — M9.2](roadmap/items/R-024-m9-2-poste-de-conduite-apercu-trajectoire-et.md) (`A-020`), puis [R-030 — M9.4](roadmap/items/R-030-m9-4-previsualisation-3d-des-trajectoires.md) (vue 3D WebGL) ou [R-025 — M9.3](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md) (assistant & inspecteur de profil).
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant `M10`/`M11`.
