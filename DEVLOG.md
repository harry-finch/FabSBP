# Journal de développement

Journal chronologique des étapes significatives de FabSBP (les faits vérifiés courants sont tenus à jour dans [STATUS.md](STATUS.md)).

## 2026-11-29 — M0 : socle du dépôt, documentation et plan de recherche

### Entrées

- Cadrage adopté : [FABSBP_MASTER_PROMPT_v1.2.md](FABSBP_MASTER_PROMPT_v1.2.md).
- Mise d’équerre FabBoard validée (`A-001`, `A-002`) et spécification validée de [R-001](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md).
- Contexte atelier fourni par l’utilisateur : ShopBot PRS (~2011) raccordée à un PC Windows dédié sous SB3 (très peu utilisée, toujours supervisée), essais initiaux FabSBP prévus depuis macOS ; broche VFD, capteurs de fin de course sur XY uniquement, platine de palpage Z et futur asservissement de l’aspiration des copeaux.

### Choix

- Double licence open-source retenue : `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`), dépôt GitHub public `harry-finch/FabSBP`.
- Feuille de route structurée en 26 éléments actifs sur 21 jalons (`R-013` / `M9B` écartés suite à l’arrêt du projet FAO externe) : porte de viabilité V2xx explicite (`M4.2` / `R-023`), maquette interactive UX/UI (`M7B` / `R-027`) avant le moteur `M8`, dé-risquage matériel supervisé via CLI (`M10`–`M11`) avant l’intégration bureau `M9`–`M9A`, et séparation de sécurité entre zéros manuels (`M12.1`) et référencement XY / palpage Z motorisé (`M12.2`).
- Pile UX/UI complète installée et hiérarchisée dans [AGENTS.md](AGENTS.md) et [controller-ux-ui](.agents/skills/controller-ux-ui/SKILL.md) : `controller-ux-ui` > `fab-design-system` > `ux-modern-expert` + `fab-technical-diagram` > `svelte-core-bestpractices` + `tauri-v2` + `web-design-guidelines`.
- Conservation stricte de `ROADMAP.md`, `STATUS.md` et `DEVLOG.md` à la racine sans doublon sous `docs/`.

### Vérification

- Contrôle de conformité documentaire et de feuille de route (`fabboard roadmap lint`, `fabboard skills status`, `fabboard doctor .`).
- Vérification Git/GitHub (`git status`, fusion de `fabboard/mise-d-equerre` dans `main`, création du dépôt public `FabSBP`, publication des branches `main` et `research/v2xx-protocol`).
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE ONLY` : aucun branchement ni échange avec le contrôleur ShopBot.

### Non fait

- Aucun code Rust ou TypeScript, aucun `Cargo.toml` ni `package.json` (prévus en `R-022` / `M3.1` et `R-027` / `M7B`).
- Aucune inspection du PC Windows SB3, aucune énumération USB macOS ni capture de trames (prévues en `M1` / `R-002` et `M2` / `R-003`).

## 2026-11-29 — M1 (volet hors ligne) : recherche publique V2xx et kit de collecte atelier

### Entrées

- Validation utilisateur des actions `A-003` et `A-004` (`R-001` / `M0` passé à `livree`), démarrage de `M1` ([R-002](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)).
- Recherche documentaire publique sur les cartes ShopBot V2xx, les pilotes FTDI (`VID_0403` / `ShopBotControllerV201`), la structure Windows `C:\SbParts\`, les conventions OpenSBP (`C2`/`C3`/`C6`/`C7`) et la séparation d’architecture V2xx/SB3 vs FabMo/g2core.

### Choix

- Rédaction de [docs/protocol/V2XX_RESEARCH.md](docs/protocol/V2XX_RESEARCH.md) (avec classement strict `CONFIRMED` / `STRONGLY_INFERRED` / `HYPOTHESIS` / `UNKNOWN` et séparation des questions `M1` vs `M2`) et du gabarit [docs/hardware/SHOPBOT_2011.md](docs/hardware/SHOPBOT_2011.md) sans aucune valeur inventée.
- Préparation d’un kit autonome de collecte lecture seule dans [docs/hardware/collecte-m1/](docs/hardware/collecte-m1/README.md) (`README.md`, `FICHE_RELEVE_ATELIER.md`, script PowerShell `collecte-windows-sb3.ps1` compatible Windows 7/10/11 sans copie de binaires propriétaires, script macOS `collecte-macos-usb.sh` strictement passif) et du répertoire [tests/fixtures/sbp/](tests/fixtures/sbp/README.md).
- Exclusion préventive de `docs/hardware/collecte-m1/resultat-*` et `docs/hardware/collecte-m1/photos/` dans [.gitignore](.gitignore) pour éviter toute fuite involontaire de données brutes vers GitHub.
- Création de l’action FabBoard `fournir` (`A-005`) rattachée à `R-002`.

### Vérification

- `bash -n docs/hardware/collecte-m1/collecte-macos-usb.sh` : syntaxe valide.
- `fabboard roadmap lint` : conforme.
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE / PASSIVE ONLY`.

### Non fait

- Relevés physiques armoire/machine, exécution des scripts sur le PC Windows SB3 et le Mac devant le contrôleur, collecte du corpus `.sbp` réel (en attente de l’utilisateur via `A-005`).
- Aucun commit ni push effectué sans accord explicite post-`M0`.

## 2026-11-29 — Avancement hors ligne : `M3.1` (`R-022`), `M7A` (`R-009`) et `M5` (`R-006`)

### Entrées

- Accord utilisateur pour avancer au maximum hors ligne sur les éléments `specifiee` indépendants des captures protocole.

### Choix

- **`R-022` (`M3.1`)** : initialisation du workspace Cargo de 7 crates (`fabsbp-core`, `fabsbp-protocol`, `fabsbp-sbp`, `fabsbp-profile`, `fabsbp-journal`, `fabsbp-daemon`, `fabsbp-cli`) avec `unsafe_code = "forbid"`, séparation des 5 états, `tracing` et rédaction de [ADR-0001](docs/adr/ADR-0001-isolation-demon-et-ipc.md) (isolation processus démon ↔ UI sur socket Unix / Named Pipe NDJSON).
- **`R-009` (`M7A`)** : modèle TOML versionné `MachineProfile` avec type `MeasuredValue<T>` (`confirmed` vs `placeholder`), référencement par axe (`X=true, Y=true, Z=false`), platine Z, broche VFD, asservissement d’aspiration, `JobSetupRequirements` / `JobSetupOverride` non mutant, règles déterministes d’invalidation (`apply_invalidation`), profil témoin [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) et commande `fabsbp profile validate`.
- **`R-006` (`M5`)** : parseur/interpréteur OpenSBP déterministe (`SA`/`SR`, `VD` 3e paramètre officiel vérifié, `&var` + expressions arithmétiques, `MS`/`JS`/`VS`, `M2`/`M3`/`MX`/`MY`/`MZ`, `J2`/`J3`/`JX`/`JY`/`JZ`, `MH`/`JH`, `CG`, `TR`, `SO`, `PAUSE`, traduction structurée `C2`/`C3`/`C6`/`C7`, rejet explicite `GOTO`/`ON INP`/inconnues), empreintes SHA-256 source et plan, reconstruction `ProgramState` à tout indice d’événement, 2 fixtures synthétiques et commande `fabsbp sbp inspect`.

### Vérification

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` (17/17 tests verts).
- `cargo tree --workspace --depth 1` : zéro dépendance graphique dans le cœur et le démon.
- Exécution réussie de `fabsbp info`, `fabsbp profile validate profiles/shopbot-prs-atelier.toml` et `fabsbp sbp inspect` sur les 2 fixtures synthétiques.
- `fabboard roadmap lint` : conforme ; actions `A-006`, `A-007`, `A-008` créées.

### Non fait

- Aucun jalon dépendant du protocole filaire V2xx (`R-004`, `R-005`, `R-007`, `R-008`, `R-010`, `R-027`…) n’a été implémenté (tous attendent `M1`–`M4.2` ou leur spécification).
- Aucun `git push` effectué sans accord explicite.
