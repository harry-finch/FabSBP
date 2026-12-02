# État du projet

**Jalons livrés : `M0` (`R-001`), `M1` (`R-002`), `M2` (`R-003`), `M3.1` (`R-022`), `M3.2` (`R-004`), `M5` (`R-006`), `M6` (`R-007`), `M7` (`R-008`), `M7A` (`R-009`), `M7B` (`R-027`), `M8` (`R-010`). Jalon prêt à tester (`a-tester`) : `M9.1` ([R-011](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md), application bureau Tauri v2 + processus `fabsbp-daemon` isolé sur socket Unix NDJSON — `A-019`). En cours (`en-cours`) : `M4.1` ([R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md), sonde macOS lecture seule `LEVEL 2` en attente d’accès atelier — `A-017`) (02/12/2026).** Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Workspace Rust headless de 7 crates (`Cargo.toml`, `exclude = ["ui/src-tauri"]`, `unsafe_code = "forbid"`, zéro dépendance UI) incluant le binaire autonome **`fabsbp-daemon`** (socket Unix `0600` NDJSON), les codecs/rejeu/`stepgen`/sonde `nusb` (`fabsbp-protocol`), le journal `M6`, le profil `M7A`, le compilateur/timing `M5`/`M7`, le moteur `M8` et la CLI `fabsbp` ; + **application bureau Tauri v2 (`ui/src-tauri/`)** encapsulant `ui/` (Svelte 5 `M7B`) et son client IPC typé (`daemonClient.svelte.ts`). |
| Feuille de route | **11 livrés sur 29** (`R-001`, `R-002`, `R-003`, `R-022`, `R-004`, `R-006`, `R-007`, `R-008`, `R-009`, `R-027`, `R-010`, 38 %). 1 `a-tester` (`R-011` / `M9.1`), 1 `en-cours` (`R-005` / `M4.1`), 14 `specifiee` (`R-023`, `M9.2`–`M17` dont `R-030` vue 3D), 2 `idee` (`R-028` palette `⌘K`, `R-029` origines travail mémorisées + futur fin de course Z). |
| Architecture | Isolation stricte processus `fabsbp-daemon` ↔ WebView Tauri v2 (`ADR-0001`) : `cargo tree --workspace` confirme zéro dépendance GUI dans le cœur/démon ; fonctionnement non bloquant machine éteinte (`V2xx : Hors ligne`, `COM7 : Hors ligne`), survie du démon à la fermeture/crash UI, arrêt `window.blur` relayé au démon. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (commit local `M9.1` non poussé, en attente de validation). |
| Version à essayer | App bureau macOS Tauri v2 (`cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`) + CLI `fabsbp sim run` + sonde atelier `M4.1` dès retour au labo. |
| Identité FabBoard | Figure `gantry`, logo `ui/public/logo.svg` (+ icônes Tauri `.icns`/`.ico`/PNG générées), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Rust cœur : `cargo test --workspace` (**34/34 verts**, incluant le test de survie/reconnexion IPC sur socket Unix `0600`), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement) ; Tauri v2 (`ui/src-tauri`) : `cargo clippy --all-targets -- -D warnings` & `cargo build` (OK, Tauri `2.11.6`, `unsafe_code = "forbid"`) ; Frontend Svelte 5 (`ui/`) : `npm run check` (**0 erreur, 0 avertissement**) & `npm run build` (1,01 s) ; `fabboard roadmap lint` & `fabboard doctor .` (Rien à signaler). |
| Vérifié | Isolation processus démon ↔ Tauri v2, survie à une déconnexion client sur socket Unix `0600`, énumération USB passive non bloquante, compilation native Tauri v2.11.6 macOS arm64 et `svelte-check` 0 avertissement le 2 décembre 2026. |
| Non vérifié | Lancement visuel de la fenêtre bureau Tauri v2 par l’utilisateur (`A-019`), essai réel `M4.1` devant la ShopBot (`A-017`, reporté suite blocage d’accès labo), arbitrage `M4.2` (`R-023`), branchement complet `M9.2` (`R-024`). |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (zéro écriture USB ; sonde `M4.1` `LEVEL 2` en attente d’accès atelier). |

## Points ouverts

- **`A-019` (`R-011` / `M9.1`)** : lancer l’app bureau macOS Tauri v2 (`npm run tauri dev`), vérifier l’affichage non bloquant machine éteinte, le compteur `window.blur` et la conservation du PID démon à la réouverture.
- **`A-017` (`R-005` / `M4.1`)** : exécuter dès réouverture du labo l’essai lecture seule macOS selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

## À suivre

- À tester hors ligne : [R-011 — M9.1](roadmap/items/R-011-m9-fondations-de-l-interface-operateur.md) (`A-019`), puis [R-024 — M9.2](roadmap/items/R-024-m9-2-poste-de-conduite-apercu-trajectoire-et.md) (poste de conduite branché au moteur `M8`).
- Dès réouverture du labo : [R-005 — M4.1](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) (`A-017`) → [R-023 — M4.2](roadmap/items/R-023-m4-2-arbitrage-de-viabilite-controleur-v2xx.md) avant `M10`/`M11`.
