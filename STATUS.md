# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`), `M9.1` (`R-011`), `M9.2` (`R-024`, incluant la préservation de la pose physique lors de la définition `X0`/`Y0`). Jalon prêt à tester (`a-tester`) : `M9.4` ([R-030](roadmap/items/R-030-m9-4-previsualisation-3d-des-trajectoires.md), prévisualisation 3D WebGL/Three.js isolée dans la WebView, bascule instantanée `2D / 3D`, vues `Iso / Dessus / Face XZ / Côté YZ / Recadrer`, contrôle visuel Z `StockTop` vs `Spoilboard` avec alerte rouge sous martyr `Z < -1 mm` et hors plateau `600 × 1200 mm` — `A-021`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI/WebGL) dont le binaire **`fabsbp-daemon`** hébergeant le moteur `M8`, l’extracteur 2D/3D **`preview.rs`**, le pont **`sim_bridge.rs`** et le serveur IPC Unix `0600` ; + **application bureau Tauri v2 (`ui/src-tauri/` + `tauri-plugin-dialog`)** encapsulant le poste de conduite Svelte 5 (`ui/`) et la vue 3D WebGL paresseuse (`ToolpathViewport3D.svelte`). |
| Feuille de route | **13 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, `R-011`, `R-024`, 45 %). 1 `a-tester` (`R-030` / `M9.4`), 1 `en-cours` (`R-005` / `M4.1`), 12 `specifiee` (`R-023`, `M9.3`, `M9A`, `M10`–`M17`), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Poste de conduite Svelte 5 synchronisé au snapshot autoritaire du démon isolé (`DaemonSnapshot`), géométrie réelle compilée (`JobPreviewDto` consommée en 2D SVG et en 3D WebGL Three.js chargée à la demande sans alourdir la 2D), surlignage rouge immédiat des segments hors plateau `600 × 1200 mm` et sous-martyr `Z < -1 mm`, préservation de la position physique lors de `X0`/`Y0` (`0x81`), ETA `M7` et reprise guidée `M6`. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (`origin` à `957d837` ; commits locaux `M9.2`, fix `X0`/`Y0` `ec822b0` et `M9.4` prêts à pousser après validation). |
| Version à essayer | App bureau macOS Tauri v2 (`cd ui && npm run tauri dev`) + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**36/36 verts**, dont `setting_x0_or_y0_preserves_physical_machine_position_and_zeroes_only_that_axis`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo tree --workspace --depth 1` (zéro dépendance graphique/WebGL) ; Tauri v2 (`ui/src-tauri`) : `cargo check` (OK) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,08 s, chunk 3D séparé `ToolpathViewport3D.js`) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Vue 3D WebGL Three.js Z-haut (`ToolpathViewport3D.svelte`) branchée à `JobPreviewDto` + `theme.applied`, bascule `2D / 3D` paresseuse dans `ToolpathCanvas.svelte`, build Vite scindé, `svelte-check` 0 avertissement et **36/36** tests Rust verts le 2 décembre 2026. |
| Non vérifié | Test visuel interactif 3D `M9.4` par l’utilisateur dans l’app macOS (`A-021`), essai réel `M4.1` devant la ShopBot (`A-017`), arbitrage `M4.2` (`R-023`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (faux contrôleur `FakeV2xxController` + `FakeSpindleModbus` ; zéro écriture USB réelle). |

## Points ouverts

- **`A-021` (`R-030` / `M9.4`)** : tester la prévisualisation 3D (`2D / 3D`, vues `Iso / Dessus / Face XZ / Côté YZ / Recadrer`, alerte rouge sous martyr `Z < -1 mm` et hors plateau `600 × 1200 mm`, bascules `Brut` / `Rapides`, thème sombre/clair) dans l’app bureau macOS.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-030 — M9.4](roadmap/items/R-030-m9-4-previsualisation-3d-des-trajectoires.md) (`A-021`), puis au choix [R-025 — M9.3](roadmap/items/R-025-m9-3-assistant-initial-et-inspecteur-de-profil.md) (assistant & inspecteur de profil) ou [R-012 — M9A](roadmap/items/R-012-m9a-routines-atelier-integrees-et-profil.md) (routines atelier guidées + actions aspiration / changement d’outil / remontée Z).
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant `M10`/`M11`.
