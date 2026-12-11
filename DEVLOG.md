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


## 2026-12-01 — M1 : intégration des relevés atelier, profil rév. 2 et `fabsbp-sbp-0.2` sur corpus VCarve réel

### Entrées

- Collecte atelier complète (`A-005`) réalisée par l’utilisateur en `LEVEL 0` : 4 photos d’armoire/machine, fiche `FICHE_RELEVE_ATELIER.md`, export Windows 7 Pro 64-bit / SB3 `3.8.42` (`collecte-windows-sb3.ps1` corrigé pour PowerShell 2.0), trace passive macOS (`macOS 26.5.2 arm64`, `collecte-macos-usb.sh`), 3 fichiers `.sbp` VCarve réels, retour nominal vérifié sur SB3, et amendement utilisateur sur l’épaisseur de la platine Z (`3.2 mm`, cohérent avec `&my_ZzeroThickness = 3.2`).

### Choix

- **Correction matérielle majeure (`CONFIRMED`)** : le contrôleur n’est pas un pont FTDI (`VID_0403`) mais un **Silicon Labs CP210x** à `VID`/`PID` personnalisé ShopBot (`VID_10C4` / `PID_83C4`, pilotes Windows `slabbus.sys` / `slabser.sys` v4.40.1.0), avec **deux liens USB distincts** : `ShopBot Controller` (`COM6`, firmware `222`, PCB `P/N 00249`, Control Box `PRSS052016I2SCB04414` = PRS Standard 96×48 mai 2016) et `SpindleControl` (`COM7`, broche `HSD AT/MT 1073-070`, `18000 rpm`, `1.7 kW`).
- **Voie macOS sans pilote noyau** : `ioreg` énumère directement `0x10C4:0x83C4` sans créer de `/dev/cu.usbserial-*` ; le protocole USB CP210x étant ouvert, FabSBP pourra piloter les deux interfaces depuis l’espace utilisateur Rust (`rusb`/`nusb`) en les distinguant par chaîne `USB Serial Number` / `Product Name`.
- **Mise à jour documentaire et profil** : remplissage complet de [docs/hardware/SHOPBOT_2011.md](docs/hardware/SHOPBOT_2011.md), refonte factuelle de [docs/protocol/V2XX_RESEARCH.md](docs/protocol/V2XX_RESEARCH.md) (avec questions priorisées pour `M2` sur `COM6` et `COM7`), archivage des 3 fichiers `.sbp` réels dans [tests/fixtures/sbp/atelier/](tests/fixtures/sbp/README.md) (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`), et passage de [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) en révision 2 (réduction de 15 à 4 `placeholder`).
- **Durcissement OpenSBP (`fabsbp-sbp-0.2`)** : prise en charge du garde d’unités canonique VCarve (`IF %(25)=0 THEN GOTO UNIT_ERROR` + étiquette terminale `UNIT_ERROR:` après `END`, tout en maintenant le rejet strict des `GOTO`/`IF`/`ON INP` arbitraires), des hooks `CN, 90` / `C9`, de la syntaxe réelle d’arc 7 paramètres `CG, ,X,Y,I,J,T,-1|1`, et extraction structurée des indices de préparation (`&PWZorigin` → `StockTop` vs `Spoilboard`, `&PWSafeZ`, `&PWMaterial`, `&Tool`).
- **Suivi feuille de route** : clôture de `A-005`, passage de `R-022` (`M3.1`) à `livree` suite à la validation utilisateur `A-006`, passage de `R-002` (`M1`) à `a-tester` et création de l’action de validation `A-009`.

### Vérification

- `cargo fmt --all -- --check` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 erreur, 0 avertissement.
- `cargo test --workspace` : 18/18 tests verts (incluant la compilation et l’extraction de `JobMetadataHints` sur `contour-1.sbp`, `tr9.sbp` et `trophee.sbp`).
- `cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml` : OK (rév. 2, 4 `placeholder`).
- `cargo run -p fabsbp-cli -- sbp inspect` vérifié sur les 3 fichiers `.sbp` réels de l’atelier.
- `fabboard roadmap render`, `fabboard roadmap lint`, `fabboard doctor .` : conformes ; aucune donnée brute (`resultat-*`, `photos/`) ni binaire propriétaire suivi par Git.
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE / PASSIVE ONLY`.

### Non fait

- Aucune capture USB (`USBPcap` / `Wireshark`) lancée (réservée à `M2` / `R-003` après approbation humaine explicite).
- Aucun `git push` exécuté sans accord explicite de l’utilisateur.


## 2026-12-01 — Validation `M1`/`M5`/`M7A`, publication `origin` et lancement parallèle `M2` + `M7B`

### Entrées

- Validation explicite par l’utilisateur de `M1` (`R-002` / `A-009`), `M7A` (`R-009` / `A-007`) et `M5` (`R-006` / `A-008`), autorisation de pousser `research/v2xx-protocol` vers `origin`, et feu vert pour engager en parallèle `M2` (`R-003`, `LEVEL 1 — PASSIVE OBSERVATION`) et `M7B` (`R-027`, maquette interactive hors ligne).

### Choix

- **Clôture et publication** : `R-002`, `R-006` et `R-009` passés à `livree` ; branche `research/v2xx-protocol` poussée sur `origin` (`ab696ca`).
- **Ouverture `M2` (`R-003`, `LEVEL 1`)** : rédaction de [docs/protocol/CAPTURE_PROTOCOL.md](docs/protocol/CAPTURE_PROTOCOL.md) ciblé Windows 7 Pro 64-bit (`USBPcap` v1.5.4.0 seul via `USBPcapCMD.exe`, compatible Win7 sans Wireshark 4.x), création du kit [docs/protocol/collecte-m2/](docs/protocol/collecte-m2/README.md) avec [JOURNAL_CAPTURES_M2.md](docs/protocol/collecte-m2/JOURNAL_CAPTURES_M2.md) et fichier témoin en l’air sans broche [test-air-m2.sbp](docs/protocol/collecte-m2/test-air-m2.sbp) (`X=[0, 40]`, `Y=[0, 40]`, `Z=[10, 20] mm`, 0 commande `SO`/`TR`), exclusion de `docs/protocol/collecte-m2/captures/` dans `.gitignore`, et création de l’action `A-010`.
- **Ouverture `M7B` (`R-027`, hors ligne)** : diagnostic des 5 frictions cognitives dans [docs/UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md), initialisation de `ui/` sur le starter `fab-design-system` (`Svelte 5 + Vite + TypeScript`, identité `#38BDF8` / `#0284C7`, logo portique [ui/public/logo.svg](ui/public/logo.svg), `@lucasmarkes/hairline` installé), implémentation d’un comparateur interactif en direct des **2 variantes d’agencement** (**Variante A · Cockpit 3 colonnes Fab** vs **Variante B · Pupitre panoramique + bandeau fixe**) avec thèmes sombre/clair, FR/EN, `mm`/`pouces`, `tabular-nums`, garde-fous `controller-ux-ui` (`Pause`/`Stop` `40 px`, `Espace` = Pause uniquement, `window.blur`), enregistrement de la cible `[[test]]` et du `logo` dans [roadmap/projet.toml](roadmap/projet.toml), et création de l’action `A-011`.

### Vérification

- `cargo run -p fabsbp-cli -- sbp inspect docs/protocol/collecte-m2/test-air-m2.sbp` : 16 événements, `broche=0, sorties=0`, `Z=[10, 20] mm`.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` : 18/18 verts.
- `cd ui && npm run check && npm run build` : 0 erreur, 0 avertissement Svelte/a11y, bundle construit en 1,20 s.
- `fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conforme, 0 avertissement.

### Non fait

- Les captures `.pcapng` `M2` attendent la séance atelier sur le PC Windows 7 (`A-010`).
- Les 7 scénarios complets et les 4 schémas techniques vectoriels de `M7B` attendent le choix entre **Variante A** et **Variante B** (`A-011`).


## 2026-12-01 — Correction plateau réel `600 × 1200 mm` et livraison `M7B` complète en Variante A

### Entrées

- Décision utilisateur (`A-011`) retenant la **Variante A (Cockpit 3 colonnes)** et précisant 5 exigences terrain : (1) envoi de la fraise à des coordonnées précises X/Y/Z, (2) définition manuelle séparée de `X0`, `Y0` et `Z0`, (3) bouton manuel marche/arrêt aspiration sur sortie contrôleur, (4) choix `Dessus du brut` vs `Plateau / martyr` lors du `Z0` avec indicateur visible, et (5) **correction des dimensions physiques du plateau à `X = 600 mm × Y = 1200 mm`** (prévalant sur le défaut `96 × 48"` de `shopbot.ini`).

### Choix

- **Correction matérielle & profil rév. 3** : mise à jour de [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) (`revision = 3`, `x_max_mm = 600.0`, `y_max_mm = 1200.0`) et de [docs/hardware/SHOPBOT_2011.md](docs/hardware/SHOPBOT_2011.md) (cohérent avec `tr9.sbp` `X=567 mm` et `contour-1.sbp` `Y=750 mm`).
- **Maquette complète `M7B` en Variante A (`ui/`)** :
  - Ajout de [GoToCoordinates.svelte](ui/src/components/GoToCoordinates.svelte) (repère Travail/Machine, option Z sécurité d’abord, bornage `600 × 1200 × 152,4 mm`, validation explicite sans émission au fil de la frappe),
  - Ajout de [ManualZeroPanel.svelte](ui/src/components/ManualZeroPanel.svelte) (`X0`, `Y0`, `Z0` manuel et `Palper Z 3,2 mm` séparés + sélecteur `Dessus du brut` vs `Plateau / martyr` avec blocage automatique en cas de discordance face au `.sbp`),
  - Ajout de la commande manuelle d’aspiration (`OUT5` par défaut, configurable `OUT5`–`OUT12`) dans [TrustStrip.svelte](ui/src/components/TrustStrip.svelte) et dans l’écran Profil,
  - Mise à l’échelle portrait 1:2 (`600 × 1200 mm`) du canevas [ToolpathCanvas.svelte](ui/src/components/ToolpathCanvas.svelte) avec sélection des 3 fichiers `.sbp` réels de l’atelier,
  - Ajout des 4 schémas techniques vectoriels (`fab-technical-diagram`, sombre + clair) dans [TechnicalDiagram.svelte](ui/src/components/TechnicalDiagram.svelte) (`Axes 600 × 1200`, `Origine XY`, `Z Brut vs Plateau`, `Platine Z 3,2 mm`),
  - Assemblage des **7 scénarios complets** dans [WorkspaceScenarios.svelte](ui/src/components/WorkspaceScenarios.svelte) (incluant la figure Hairline `gantry` à l’état vide via `ui/public/illustrations/kernel.js` + `gantry.js` non modifiés, le verrou de ré-entrée après jog en pause, et la reprise guidée `R017` à 4 cases obligatoires),
  - Contrat d’états finalisé pour `M8`/`M9` dans [docs/UX_ARCHITECTURE.md](docs/UX_ARCHITECTURE.md), passage de `R-027` à `a-tester` et création de l’action `A-012`.

### Vérification

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` : 18/18 verts.
- `cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml` : OK (`rev 3`, `600 × 1200 mm`, 4 `placeholder`).
- `cd ui && npm run check && npm run build` : 0 erreur, 0 avertissement Svelte/a11y, build 1,00 s.
- `fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conforme, rien à signaler.

### Non fait

- Validation utilisateur dans le navigateur (`A-012`) avant clôture de `R-027` (`M7B`).
- Captures passives `USBPcap` atelier (`A-010`) pour `M2`.


## 2026-12-01 — M2 (`R-003`) : décodage complet du protocole filaire ShopBot V2xx (fw `222`)

### Entrées

- 6 captures passives `USBPcap` réalisées par l’utilisateur sur Windows 7 Pro 64-bit / SB3 `3.8.42` (`LEVEL 1 — PASSIVE OBSERVATION`, rangées hors Git dans `docs/protocol/collecte-m2/captures/*.pcapng`) couvrant simultanément `dev=2` (`ShopBot Controller COM6`) et `dev=3` (`SpindleControl COM7`) : ouverture/repos (`01`), palpage Z platine `3,2 mm` (`02`), jogs ±X/±Y/±Z (`03`), `test-air-m2.sbp` avec arc `CG` et `PAUSE 2` (`04`), pause/reprise/abandon (`05`), et broche `TR 10000 / C6 / TR 12000 / C7` (`06`). Retour nominal SB3 confirmé par l’utilisateur.

### Choix

- **Spécification empirique complète** consignée dans [docs/protocol/V2XX_WIRE_FORMAT.md](docs/protocol/V2XX_WIRE_FORMAT.md) et échantillons annotés dans [docs/protocol/samples/m2-annotated-samples.json](docs/protocol/samples/m2-annotated-samples.json) :
  - **Transport CP210x (`CONFIRMED`)** : `921 600 bps`, `8N1`, `ep 0x01 OUT` / `ep 0x81 IN`, requêtes vendeur CP210x standard (`RESET`, `IFC_ENABLE`, `SET_BAUDDIV=0x0004`, `SET_LINE_CTL=0x0800`, `SET_FLOW`, `PURGE`) — directement pilotable depuis macOS en espace utilisateur (`rusb`/`nusb`) sans pilote noyau.
  - **Commandes 6/38 octets & statut `ST50` (`CONFIRMED`)** : `0xE0` sondage → `ST50` (50 B : `byte[0]=0xDE` fw `222`, `bytes[18..29]` compteurs matériels 32 bits `X, Y, Z` big-endian exacts à `±0 pas`, `bytes[44..45]` compteur cumulé de pas, `byte[49]` miroir sorties `OUT1`/`OUT4`), `0x80 40` identité 64 B ASCII, `0x81` écriture 38 B des registres de position matériels, `0xF0` sorties, `0xF9` taille de bloc (`128`/`192`/`1024 B`).
  - **Flux de pas, tampon circulaire 8 emplacements & acquittements `ACK6` (`CONFIRMED`)** : somme de contrôle `SUM mod 256` vérifiée sur **377 / 377 blocs** ; `ACK6` (6 B) confirme la mise en file (`ack[0]` = emplacements libres `7..1`, `ack[1]` = seq, `ack[2..3]` = entrées temps réel) tandis que `ST50` confirme l’exécution physique réelle (`±0 pas`) ; bytecode de pas (`74 00`, `40 <dir> 00 00 00 00 <t_hi> <t_lo>`, `6x <t_lo>` mappant `0xF0..0xFF`, `0x02`/`0x04`/`0x06`/`0x08` + pas bi-axe interpolés `0x03`/`0x05`, `78` fin de flux) décodé à **`±0 pas`** avec horloge timer ≈ **`7,3728 MHz`** (`8 × 921 600 bps`).
  - **Pause, reprise, palpage Z & override (`CONFIRMED` / `STRONGLY_INFERRED`)** : pause propre par rampe de décélération hôte dans le bloc `192 B` suivant clos par `0x78` + vidage `< 0,9 s` + arrêt exact confirmé par `ST50` ; palpage Z (`02`) stoppé matériellement par `IN1` avec `0x81` à `Z = 289` (`3,20 mm`) ; surcharge d’avance live faisable côté hôte sans limite firmware ; `COM7` (`SpindleControl`) resté silencieux sous SB3 (explication du constat utilisateur que la vitesse broche ne variait pas — à qualifier avant `M15`).
- Clôture de `A-010`, passage de `R-003` (`M2`) à `a-tester`, création de l’action de validation `A-013`.

### Vérification

- Analyse Python reproductible sur les 6 captures `.pcapng` : `377/377` checksums exacts, `±0 pas` sur `02`, `03` (6 jogs), `04` (`16 534 pas` carré + arc `CG`) et `05` (2 pauses + reprise + abandon).
- `cargo test --workspace` : 18/18 verts ; `fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conforme, rien à signaler.
- Vérification Git : aucune capture brute `.pcapng` suivie (`docs/protocol/collecte-m2/captures/` ignoré).

### Non fait

- Aucun octet émis par FabSBP (autorité `LEVEL 1` strictement respectée).
- Aucun code de décodeur Rust (`R-004` / `M3.2`) ni de sonde lecture seule macOS (`R-005` / `M4.1`) engagé avant la validation humaine de `M2` (`A-013`).


## 2026-12-01 — M3.2 (`R-004`) : codecs V2xx/Modbus, lecteur `USBPcap` et faux contrôleur Rust

### Entrées

- Validation utilisateur de `M2` (`R-003` passé à `livree`, branche `research/v2xx-protocol` poussée sur `origin` jusqu’à `45aa6e7`) et feu vert pour enchaîner sur `M3.2` (`R-004`).

### Choix

- Spécification complète de [R-004](roadmap/items/R-004-m3-rejeu-du-protocole-et-faux-controleur.md) et implémentation sans `unsafe` dans `crates/fabsbp-protocol` :
  - `src/v2xx.rs` : codecs typés `V2xxControlCommand` (`0xE0`, `0x80`, `0x81`, `0xF0`, `0xF9`, `Raw6`), `V2xxStatus50` (`ST50` avec `IN1`–`IN4`, `XYZ` 32 bits, `tot`, miroir `OUT1`/`OUT4`), `V2xxMotionAck6` (`ACK6`), blocs `128`/`192`/`1024 B` (`SUM mod 256`), `HardwareStopCondition` (`0x40`) et décodeur strict `decode_step_stream` (fail-closed sur opcode inconnu).
  - `src/spindle_modbus.rs` : codec Modbus RTU `COM7` (`CRC-16/MODBUS`, FC `0x03` reg `0x0023` et FC `0x10` reg `0x0280`).
  - `src/pcap.rs` : lecteur pur Rust `.pcap`/`.pcapng` (`LINKTYPE_USBPCAP = 249`) et vérificateur de rejeu `replay_capture_file`.
  - `src/fake.rs` : trait `V2xxByteTransport`, `DriverLifecycleState`, `BlockDeliveryState` (séparant explicitement `ControllerBuffered` et `ExecutionConfirmed`), `FakeV2xxController` (arrêt matériel sur `IN1`/`IN2`/`IN3`, tampon 8 emplacements, injection de pannes `Disconnect` / `IN4` / checksum) et `FakeSpindleModbus`.
- Ajout de la sous-commande CLI `fabsbp protocol replay <capture.pcapng> [--json]` dans `crates/fabsbp-cli`.
- Passage de `R-004` à `a-tester` et création de l’action `A-014`.

### Vérification

- `cargo fmt --all -- --check` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **22/22 verts** (dont le rejeu automatique des 8 captures locales `M2` : `507/507` blocs `COM6` + `24` trames Modbus RTU `COM7` vérifiés en `0,03 s`).
- Exécution CLI `fabsbp protocol replay` vérifiée sur `04-sbp-air-nominal.pcapng`, `07-xy0.pcapng` et `08-spindle.pcapng`.
- `fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conforme, rien à signaler.
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE ONLY`.

### Non fait

- Aucun pilote USB réel (`rusb`/`nusb`) ajouté dans `M3.2` (réservé à `M4.1` / `R-005` en `LEVEL 2` lecture seule).
- Aucun `git push` effectué pour le commit `M3.2` sans accord explicite.


## 2026-12-01 — Avancement hors ligne `M6` (`R-007`) + `M7` (`R-008`) et préparation `M4.1` (`R-005`, sonde macOS lecture seule)

### Entrées

- Validation utilisateur de `M3.2` (`R-004` passé à `livree`, `research/v2xx-protocol` poussée sur `origin` à `3146c49`) et consigne : avancer hors ligne sur `M6` + `M7`, puis préparer la sonde réelle lecture seule macOS (`M4.1` / `LEVEL 2`) pour l’essai atelier de demain matin.

### Choix

- **`M6` (`R-007` — Journal durable et reprise sûre, `a-tester` / `A-015`)** :
  - Implémentation dans `crates/fabsbp-journal` de `AppendJournal` (NDJSON append-only avec `sync_data` sur jalons, tolérant à une ligne finale tronquée après coupure) et de `plan_recovery` / `verify_job_identity` (`src/store.rs`, `src/recovery.rs`) : vérification SHA-256 source/plan/profil, dégradation selon les 6 classes d’incident (`FailureClass`), filtrage des hooks non rejouables (`C2`/`C3`/`C9`, pauses), séquence explicite de ré-entrée (`SafeZ` → XY → broche → plongée) et distinction stricte `FastResumePossible` (crash UI seul) vs `GuidedRecoveryRequired`.
  - Documentation complète dans [docs/recovery/RECOVERY_MODEL.md](docs/recovery/RECOVERY_MODEL.md).
- **`M7` (`R-008` — Estimation du temps, ETA et chronologie, `a-tester` / `A-016`)** :
  - Implémentation dans `crates/fabsbp-sbp/src/timing.rs` de `estimate_plan_timeline`, `compute_runtime_eta`, `TimingAssumptions`, `JobTimeline` et `RuntimeEtaSnapshot` : progression calculée depuis le plan d’exécution (jamais depuis les lignes `.sbp`), durée prévue séparée de l’ETA ajustée, surcharge d’avance appliquée uniquement aux segments de coupe restants (jamais aux rapides ni aux pauses).
  - Intégration directe dans `fabsbp sbp inspect` (`contour-1.sbp` = `04:26`, `tr9.sbp` = `05:34`, `trophee.sbp` = `01:58`).
- **`M4.1` (`R-005` — Préparation sonde lecture seule macOS `LEVEL 2`, `en-cours` / `A-017`)** :
  - Spécification complète de [R-005](roadmap/items/R-005-m4-connexion-reelle-en-lecture-seule.md) et implémentation sans `unsafe` sur `nusb 0.2` (IOKit natif macOS sans pilote noyau) dans `crates/fabsbp-protocol/src/live_readonly.rs` : énumération passive `LEVEL 0` (`list_shopbot_usb_devices` classant `SHOPBOTCONTROLLER…` vs `SPINDLECONTROL…`), sonde `LEVEL 2` incapable par construction d’émettre une écriture (uniquement `0x80 40`, `0xE0`, et Modbus `FC 0x03 reg 0x0023`), fermeture propre `IFC_ENABLE = 0` sur `Drop`, anti-veille macOS RAII via `caffeinate -i -w <pid>`.
  - Ajout en CLI de `fabsbp probe list` (`LEVEL 0`) et `fabsbp probe read-only --live-read-only [--polls N] [--interval-ms MS] [--include-spindle]` (`LEVEL 2`).
  - Rédaction de la fiche d’essai atelier pas-à-pas [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

### Vérification

- `cargo fmt --all -- --check` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **28/28 verts** (incluant 3 tests `fabsbp-journal`, 2 nouveaux tests timing `fabsbp-sbp`, et les tests de garde `LEVEL 0` + classification série `M4.1`).
- `cargo run -p fabsbp-cli -- probe list` : OK hors machine (`0` périphérique `0x10C4:0x83C4`, zéro ouverture USB).
- `cargo run -p fabsbp-cli -- probe read-only` (sans `--live-read-only`) : refus fermé `AuthorityDenied` confirmé.
- `fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conforme.

### Non fait

- Aucun essai réel sur le contrôleur V2xx ou `SpindleControl` exécuté par l’agent (`R-005` reste `en-cours` en attente de la manipulation opérateur demain matin via `A-017`).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — Validation `M6`/`M7`, spécification complète (`M8`–`M17` + `R-030` 3D) et livraison hors ligne `M8` (`R-010`)

### Entrées

- Validation utilisateur des spécifications `M8`–`M17` et `R-030` (`M9.4` prévisualisation 3D), ajout des idées `R-028` (palette `⌘K`) et `R-029` (origines travail mémorisées + futur fin de course Z), validation utilisateur de `M6` (`A-015`) et `M7` (`A-016`), et accord explicite pour développer `M8` (`R-010`) hors ligne (`LEVEL 0`) en attendant la réouverture du labo pour `M4.1`.

### Choix

- **Clôture `M6` (`R-007`) et `M7` (`R-008`)** : passés à `livree` avec actions `A-015` et `A-016` clôturées.
- **Générateur de flux de pas V2xx (`crates/fabsbp-protocol/src/stepgen.rs`)** :
  - Encodeur DDA Bresenham 3D déterministe pour linéaires (`M2`/`M3`/`J2`/`J3`) et discrétisation d’arcs `CG` à erreur cumulée nulle (`±0 pas`), encodés en blocs `192 B` / `1024 B` avec somme de contrôle `SUM mod 256` et opcodes courts `0x6x` haute vitesse.
  - Garde critique découverte en testant `tr9.sbp` (2 944 événements, 72 arcs) : `pack_stream_into_blocks` ne coupe jamais un opcode multi-octets (`74 00`, `40 ..`, `6x ..`) sur une frontière de bloc `191/1023 B` et ré-émet l’en-tête `0x40` actif en tête de bloc de continuation pour garantir un décodage exact lors des vidages intermédiaires du tampon circulaire 8 emplacements.
- **Prévol translaté & butées logicielles (`crates/fabsbp-daemon/src/preflight.rs`)** :
  - `check_machine_target_soft_limits` bloquant tout mouvement hors enveloppe `[0, 600] × [0, 1200]` mm (et Z si référencé), avec avertissement explicite si un axe n’est pas encore référencé.
  - `evaluate_preflight` vérifiant `work_origin_machine_mm + plan.bounds_mm`, la cohérence `StockTop`/`Spoilboard` et la tolérance de pénétration martyr.
- **Moteur d’exécution `M8` (`crates/fabsbp-daemon/src/engine.rs`)** :
  - `SimulationEngine` assemblant `FakeV2xxController`, `FakeSpindleModbus`, `AppendJournal`, `JobTimeline`/`RuntimeEtaSnapshot` et les 5 domaines d’état : prévol, streaming `ACK6` vs confirmation `ST50`, `Feed override` coupe seule, `PauseConfirmed`, `ManualIntervention` avec verrouillage de reprise directe après jog en pause, `prepare_reentry` (`SafeZ → XY → Z`), `abort_job`, injection de pannes (`Disconnect`, `IN4` Stop, `Checksum`) avec invalidation physique et génération de `RecoveryPlan` depuis le journal sur disque.
- **Harnais CLI supervisé (`crates/fabsbp-cli/src/sim.rs`)** : sous-commande `fabsbp sim run` couvrant exécution nominale, override, pause/jog/ré-entrée, refus hors plateau et injection de pannes + plan de reprise.

### Vérification

- `cargo fmt --all -- --check` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **33/33 verts** (incluant `stepgen` `±0 pas`, prévol `-X`/`+X`/`Spoilboard`, exécution complète de `trophee.sbp`, `tr9.sbp` 72 arcs, `contour-1.sbp` avec panne USB et `IN4` Stop).
- Exécutions CLI `fabsbp sim run` vérifiées sur `trophee.sbp` (`1 525` blocs, `14 850 tr/min`, pause/jog/ré-entrée), `tr9.sbp --work-x 50` (refus `+17,15 mm` hors plateau) et `contour-1.sbp --inject-fault disconnect` (`Faulted` → `GuidedRecovery` ligne 35).
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE ONLY`.

### Non fait

- Aucun accès matériel USB exécuté (`M4.1` / `R-005` reste `en-cours` en attente de la réouverture du labo ; `M4.2` reste obligatoire avant tout essai `M10`/`M11`).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9.1` (`R-011`) : socle bureau Tauri v2, binaire `fabsbp-daemon` isolé et IPC Unix NDJSON

### Entrées

- Validation utilisateur de `M8` (`R-010` livré et poussé à `472ef46`), enrichissement de `R-012` (`M9A`) avec `post_probe_retract` (fin de course Z haut) et la séquence `tool_change_actions`, et feu vert pour développer `M9.1` (`R-011`) hors ligne.

### Choix

- **Binaire autonome `fabsbp-daemon` + IPC Unix `0600` (`ADR-0001`)** :
  - Ajout de `crates/fabsbp-daemon/src/ipc_unix.rs` (serveur & client NDJSON sur socket Unix utilisateur `0600`, sans port TCP, résistant aux déconnexions/redémarrages clients) et du binaire `crates/fabsbp-daemon/src/main.rs`.
  - Enrichissement de `DaemonSnapshot` avec `daemon_pid`, `uptime_ms`, présence USB passive non bloquante (`v2xx_usb_present`, `spindle_usb_present` via `list_shopbot_usb_devices` `LEVEL 0`), `blur_stop_count` et `heartbeat_count`, ainsi que les requêtes `WindowBlurStopJog` et `ShutdownIfIdle`.
- **Application bureau Tauri v2 (`ui/src-tauri/`)** :
  - Exclusion explicite de `ui/src-tauri` dans le `Cargo.toml` racine (`exclude = ["ui/src-tauri"]`) afin que le workspace cœur reste 100 % sans dépendance GUI (`cargo tree --workspace` vérifié), avec `resolver = "3"` (`rust-version = "1.88"`) résolvant Tauri `2.11.6` sans `unsafe`.
  - Lancement automatique et détaché de `fabsbp-daemon` au démarrage (ou rattachement s’il tourne déjà sur le socket Unix) ; pont de commandes Tauri typées (`daemon_ping`, `daemon_snapshot`, `daemon_heartbeat`, `daemon_window_blur`, `daemon_shutdown_if_idle`), capacités minimales `capabilities/default.json`, CSP stricte et génération des icônes bureau `.icns`/`.ico`/PNG depuis `ui/public/logo.svg`.
- **Client IPC Svelte 5 non bloquant (`ui/src/lib/daemonClient.svelte.ts`)** :
  - Détection propre Tauri v2 vs mode navigateur (`npm run dev`), sondage non bloquant du démon, affichage dans la barre d’état (`Démon #<PID> · IPC v1`, `V2xx : En ligne/Hors ligne · COM7 : OK/Hors ligne`, bouton `Reconnecter démon` si besoin), et relais de `window.blur` vers `daemon_window_blur`.

### Vérification

- `cargo fmt --all -- --check` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **34/34 verts** (incluant `unix_socket_daemon_survives_client_disconnect_and_serves_reconnected_ui`).
- `cargo tree --workspace --depth 1` : zéro dépendance graphique/Tauri dans les 7 crates cœur/démon.
- `cd ui/src-tauri && cargo clippy --all-targets -- -D warnings && cargo build` : OK (`tauri 2.11.6`, 0 avertissement).
- `cd ui && npm run check && npm run build` : **0 erreur, 0 avertissement** Svelte/a11y, build en 1,01 s.
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.

### Non fait

- Vérification visuelle interactive dans la fenêtre native macOS (`A-019` en attente de l’utilisateur).
- Branchement des actions de conduite `M8` (chargement `.sbp` disque, simulation live, diagnostics) réservé à `M9.2` (`R-024`).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9.2` (`R-024`) : poste de conduite branché au moteur `M8`, aperçu réel `600 × 1200 mm` et diagnostics

### Entrées

- Validation utilisateur de `M9.1` (`R-011` livré et poussé à `957d837`) et accord explicite pour enchaîner hors ligne sur `M9.2` (`R-024`).

### Choix

- **Moteur `M8` + extracteur géométrique 2D/3D dans `fabsbp-daemon`** :
  - Ajout de `crates/fabsbp-daemon/src/preview.rs` (`PreviewSegment`, `JobPreviewDto` incluant `z0`/`z1` dès maintenant pour réutilisation directe par la vue 3D `M9.4` / `R-030`) et `crates/fabsbp-daemon/src/sim_bridge.rs` (`SimSession` hébergeant `SimulationEngine`, `PreflightReport`, `RecoveryPlan` et journal NDJSON).
  - Extension du contrat IPC (`LoadSbpFile`, `GetJobPreview`, `SimHomeXy`, `SimSetWorkOrigin`, `SimSetZReference`, `SimConfirmToolFixture`, `SimStartJob`, `SimStepBatch`, `SimRequestPause`, `SimManualJog`, `SimGoTo`, `SimPrepareReentry`, `SimResumeJob`, `SimAbortJob`, `SimSetFeedOverride`, `SimToggleDust`, `SimInjectFault`, `SimResetFault`) avec encodage `serde` adjacent (`tag = "kind", content = "data"`) pour assurer un round-trip JSON sans erreur des cartes `BTreeMap<u8, bool>` (`reported_inputs`/`reported_outputs`).
- **Dialogue natif macOS & relais IPC (`ui/src-tauri/`)** :
  - Ajout de `tauri-plugin-dialog 2.7.3` (`dialog:default` dans `capabilities/default.json`), de la commande `pick_sbp_file` (dialogue natif macOS filtré `.sbp`), de `list_workshop_fixtures` et du routeur typé `daemon_request`.
- **Poste de conduite Svelte 5 connecté (`ui/src/`)** :
  - `daemonClient.svelte.ts` + `mockMachine.svelte.ts` : synchronisation autoritaire depuis `DaemonSnapshot`, avance fluide en temps réel (`SimStepBatch`), ouverture native `.sbp` ou 1 clic sur les 3 fichiers atelier, prévol bloquant avec raison exacte dans `SafetyCluster` et `Alerts`.
  - `ToolpathCanvas.svelte` : rendu vectoriel des vrais segments compilés (`path-rapid`, `path-done`, `path-planned`) positionnés à `(originOffsetX, originOffsetY)` sur le plateau `600 × 1200 mm`, avec **surlignage rouge immédiat (`path-oob`)** de tout segment hors limites.
  - `ProgressFooter.svelte`, `WorkspaceScenarios.svelte` et `App.svelte` : ETA réelle `M7` (durée prévue 100 % vs restant ajusté par `Feed override`), affichage du vrai `RecoveryPlan` `M6` (événement, ligne source, étapes de ré-entrée), et panneau Diagnostics/Expert en direct (`IN1`–`IN4`, `OUT1`/`OUT4`, tampon `0/8`, blocs `ST50`, `COM7` RPM, injection de pannes USB/IN4).

### Vérification

- `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **35/35 verts** (dont `ipc_loads_workshop_sbp_checks_shifted_bounds_and_steps_live_simulation` sur `tr9.sbp`).
- `cd ui/src-tauri && cargo clippy --all-targets -- -D warnings && cargo build` : OK (`0` avertissement).
- `cd ui && npm run check && npm run build` : **0 erreur, 0 avertissement**, build en 1,04 s.
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.

### Non fait

- Vérification visuelle interactive `M9.2` par l’utilisateur (`A-020`).
- Vue 3D WebGL (`R-030` / `M9.4`), assistant profil (`R-025` / `M9.3`), séquences guidées (`R-012` / `M9A`) et essais réels atelier (`M4.1`+).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9.4` (`R-030`) : prévisualisation 3D WebGL des trajectoires, bascule 2D/3D et contrôle visuel Z

### Entrées

- Validation utilisateur de `M9.2` (`R-024` passé à `livree`, clôture `A-020`) et du correctif `ec822b0` (préservation de la position physique de la fraise via `0x81` lors de la définition `X0`/`Y0`), et accord explicite pour enchaîner sur `M9.4` (`R-030`).

### Choix

- **Isolation graphique stricte** : intégration de `three` + `@types/three` uniquement dans `ui/` (`ToolpathViewport3D.svelte`), chargé paresseusement à la demande via `import()` dans `ToolpathCanvas.svelte` afin de préserver un chargement 2D initial léger (`index.js` ~63 kB gzip) et zéro dépendance graphique/WebGL dans les 7 crates Rust du workspace.
- **Scène 3D CNC Z-haut (`ui/src/components/ToolpathViewport3D.svelte`)** :
  - Plateau martyr `600 × 1200 mm` à `Z = 0`, grille graduée `100 mm`, trièdre machine `M0`, repère travail `W0`, volume translucide du brut (`Z ∈ [0, épaisseur]`), plan `SafeZ` et cône outil temps réel (plein si position mesurée, filaire si estimée).
  - Réutilisation directe de `JobPreviewDto` (`x0, y0, z0, x1, y1, z1, is_rapid, event_index`) sans modification du démon ni du protocole IPC : 4 `LineSegments` GPU (`done`, `planned`, `rapid`, `oob`) mettant immédiatement en **rouge** tout segment hors plateau `600 × 1200 mm` ou plongeant sous le martyr (`Z < -1,0 mm`), avec compteur d’alerte dédié pour détecter visuellement une erreur `Dessus du brut` vs `Plateau / martyr`.
  - Vues rapides (`Iso`, `Dessus`, `Face XZ`, `Côté YZ`, `Recadrer`), `OrbitControls` amortis, bascules `Brut` et `Rapides`, synchronisation dynamique au thème actif (`theme.applied` sombre/clair/système), libération complète des buffers/matériaux WebGL au démontage et repli automatique en 2D si WebGL est indisponible.
- **Bascule `2D / 3D` (`ui/src/components/ToolpathCanvas.svelte`)** : sélecteur segmenté (`role="radiogroup"`) dans l’en-tête du canevas trajectoire, préservant exactement l’aperçu 2D SVG par défaut.

### Vérification

- `cd ui && npm run check && npm run build` : **0 erreur, 0 avertissement**, build scindé (`index.js` 194,6 kB + chunk paresseux `ToolpathViewport3D.js` 564,2 kB) en 1,08 s.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (**36/36 verts**) et `cargo tree --workspace --depth 1` (zéro dépendance UI/WebGL).
- `cargo check --manifest-path ui/src-tauri/Cargo.toml` : OK.
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.

### Non fait

- Vérification visuelle interactive 3D par l’utilisateur dans l’application bureau macOS (`A-021`).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9.3` (`R-025`) : assistant initial, inspecteur de profil TOML et surcharge ponctuelle de tâche

### Entrées

- Validation utilisateur de `M9.4` (`R-030` passé à `livree`, clôture `A-021`, push sur `origin/research/v2xx-protocol` jusqu’à `c4c15fb`) et accord explicite pour enchaîner sur `M9.3` (`R-025`).

### Choix

- **Dépôt de profils & contrat IPC dans `fabsbp-daemon`** :
  - Ajout de `crates/fabsbp-daemon/src/profile_store.rs` (`list_profiles`, `load_profile_document`, `save_profile_to_dir` avec écriture atomique temporaire + renommage, incrément déterministe de `revision` et refus structuré `PROF-001`..`PROF-009` sans jamais écrire un profil invalide).
  - Extension de `SimulationEngine` (`profile()`, `set_profile()`, `refresh_setup_state()`, `resolved_requirements()`), `SimSession` (`active_job_override: Option<JobSetupOverride>`) et du contrat IPC (`ListProfiles`, `GetActiveProfile`, `LoadProfile`, `SelectProfile`, `ValidateProfile`, `SaveProfile`, `SetJobOverride`) ainsi que du `DaemonSnapshot` (`active_profile_*`, `active_job_override`, `resolved_requirements`).
- **Assistant initial & inspecteur quotidien (`ui/src/`)** :
  - `ui/src/lib/profileTypes.ts` + méthodes typées dans `daemonClient.svelte.ts` et synchronisation dans `mockMachine.svelte.ts`.
  - `ui/src/components/ProfileWizardModal.svelte` : assistant guidé en 5 étapes courtes par tuiles visuelles et divulgation conditionnelle, illustré par les schémas vectoriels `TechnicalDiagram` (`axes`, `z_plate`, `z_reference`) et validé en direct par `fabsbp-profile`.
  - `ui/src/components/ProfileManager.svelte` : sélecteur des profils `.toml`, inspecteur compact distinguant visuellement `Confirmé` vs `Provisoire (placeholder)` sur chaque paramètre physique, refus bloquant immédiat (ex. `PROF-003`, `PROF-006`, `PROF-008`, `PROF-009`), aperçu TOML pliable, et encadré distinct **Surcharge ponctuelle de tâche (`JobSetupOverride`)** qui ne modifie jamais le fichier `.toml` de base.
  - Intégration permanente dans `AppBar.svelte` (chip `Profil · rév. N · N prov.`) et `TrustStrip.svelte` (résumé permanent des exigences du profil actif + badge `Surcharge job`).

### Vérification

- `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **38/38 verts** (dont `ipc_profile_wizard_save_reload_rejects_invalid_and_bumps_revision` et `ipc_job_override_never_mutates_base_profile_on_disk`).
- `cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml` : OK.
- `cargo check --manifest-path ui/src-tauri/Cargo.toml` & `cargo build -p fabsbp-daemon --bin fabsbp-daemon` : OK.
- `cd ui && npm run check && npm run build` : **0 erreur, 0 avertissement**, build en 1,14 s.
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.

### Non fait

- Test interactif `M9.3` par l’utilisateur dans l’app bureau macOS (`A-022`).
- Routines atelier guidées (`R-012` / `M9A`) et essais réels atelier (`M4.1`+).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9A` (`R-012`) : routines atelier guidées (avant tâche, changement d’outil, fin de tâche) et éditeur structuré

### Entrées

- Validation utilisateur de `M9.3` (`R-025` passé à `livree`, clôture `A-022`, terminologie « Réglages temporaires » et défauts atelier Plateau/platine/aspiration poussés à `4e61dc2`) et accord explicite pour enchaîner sur `M9A` (`R-012`).

### Choix

- **Extension typée du profil (`crates/fabsbp-profile`)** :
  - Ajout de `PostProbeRetract` (`safe_z` par défaut ou `top_limit_switch`), `tool_change_position_mm`, `WorkflowAction::RetractZToTopSwitch`, `WorkflowAction::MoveToToolChangePosition` et `tool_change_actions` (zéro script OpenSBP arbitraire).
  - Règles de validation **`PROF-010`** (refus de `TopLimitSwitch` / `RetractZToTopSwitch` tant que `homing.z_has_switch = false`) et **`PROF-011`** (vérification que `park_position_mm` et `tool_change_position_mm` restent dans l’enveloppe utile `600 × 1200 × 152,4 mm`).
  - Mise à jour de [profiles/shopbot-prs-atelier.toml](profiles/shopbot-prs-atelier.toml) (`rev 5`) avec positions parcage (`300, 1100, 120`), changement d’outil (`300, 80, 120`), allumage aspiration avant tâche, séquence changement d’outil et fin de tâche complète.
- **Moteur de routines & journalisation durable (`crates/fabsbp-journal`, `crates/fabsbp-daemon`)** :
  - Ajout de `JournalRecordKind::WorkflowStepExecuted` et `JournalRecordKind::ToolChangeInvalidatedZ` dans `fabsbp-journal`, avec chemin de journal isolé par session (`NEXT_SESSION_ID`).
  - Nouveau module `crates/fabsbp-daemon/src/workflow.rs` (`WorkflowTracker`, `WorkflowSnapshotDto`) couplant strictement l’état de chaque étape (`Pending`, `Satisfied`, `Blocked`, `Invalidated`) à `MachineState` (jamais de case cochée aveuglément) ; nouveaux endpoints IPC `RunWorkflowStep`, `RunPostJobSequence`, `TriggerToolChange` ; blocage de `SimStartJob` si la séquence avant tâche n’est pas intégralement satisfaite.
- **Interface opérateur & éditeur visuel (`ui/src/`)** :
  - Nouveau composant [WorkflowChecklist.svelte](ui/src/components/WorkflowChecklist.svelte) intégré au poste de conduite (`App.svelte`) avec 3 onglets (`Avant tâche`, `Outil`, `Fin`), bouton `Déclarer un changement d’outil (invalide Z0 seul)`, bouton `Exécuter toute la séquence fin de tâche`, accès direct aux schémas vectoriels `TechnicalDiagram` et journal horodaté dépliable.
  - Éditeur visuel structuré dans [ProfileManager.svelte](ui/src/components/ProfileManager.svelte) (réordonnancement `↑`/`↓`, ajout parmi les seules actions typées autorisées avec badge d’autorité `L0`/`L5`/`L7`, choix `Remontée après palpage Z` et coordonnées parcage / changement d’outil).

### Vérification

- `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **40/40 verts** (dont `m9a_guided_pre_job_tool_change_invalidation_and_post_job_park_logged` et `rejects_top_z_switch_retract_without_z_switch_and_accepts_when_z_switch_installed`).
- `cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml` : `rev 5`, **OK**.
- `cargo check --manifest-path ui/src-tauri/Cargo.toml` & `cargo build -p fabsbp-daemon --bin fabsbp-daemon` : **OK**.
- `cd ui && npm run check && npm run build` : **0 erreur, 0 avertissement**, build en 1,16 s.
- `fabboard roadmap tidy && fabboard roadmap render && fabboard roadmap lint && fabboard doctor .` : conformes.

### Non fait

- Test interactif `M9A` par l’utilisateur dans l’app bureau macOS (`A-023`).
- Essais réels sur contrôleur ShopBot (`M4.1` / `A-017` et suite `M4.2`–`M17`).
- Aucun `git push` effectué sans accord explicite de l’utilisateur.


## 2026-12-02 — `M9A` (`R-012`) : ajustements ergonomiques atelier et validation finale

### Entrées

- Retours directs de l’opérateur lors du test interactif `A-023` dans l’app macOS.

### Choix

- **Verrouillage du profil machine en mode `Expert` (`3552c2e`)** : aucun bouton d’édition de profil en mode `Guidé` (résumé lecture seule uniquement) pour éviter toute modification involontaire en atelier partagé.
- **Bandeau de préparation guidée compact au-dessus de la vue 2D/3D (`079b6b8`, `bc9fda0`)** : retrait du panneau latéral « Routines atelier » ; le bandeau n’apparaît qu’en mode `Guidé`, affiche une étape restante à la fois avec des verbes explicites (`Confirmer`, `Référencer XY`, `Valider X0/Y0`, `Palper Z`), déroule au clic toutes les étapes restantes réalisables dans n’importe quel ordre et conserve les références établies toute la session entre les fichiers (`99c3533`).
- **Aspiration automatique, jog continu clavier et changement d’outil (`079b6b8`, `99c3533`)** : allumage automatique de l’aspiration sur `Démarrer` (coupure en fin/abandon, profil `rev 6`), mode `Continu` homme-mort souris + clavier (`← →`, `↑ ↓`, `PageUp/PageDown` ou `Maj+↑↓`, arrêt immédiat au relâchement / focus perdu), et bouton `Changement outil` dans la section Zéro Z0 (`SimGoToToolChange` : arrêt broche, invalidation Z0 seul, déplacement vers `tool_change_position_mm`).
- **Clôture & publication** : validation utilisateur de `M9A` (`R-012` → `livree`, clôture `A-023`) et push sur `origin/research/v2xx-protocol`.

### Vérification

- `cargo test --workspace` (**40/40 verts**), `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `fabsbp profile validate` (`rev 6`, OK), `cd ui && npm run check && npm run build` (**0 erreur, 0 avertissement**), `fabboard roadmap lint` & `fabboard doctor .` conformes.


## 2026-12-03 — `M4.1` (`R-005`) validé sur machine réelle & livraison de la porte `M4.2` (`R-023` / `ADR-0002`)

### Entrées

- Essai atelier réel exécuté en direct depuis macOS devant la ShopBot PRS (`PRSS052016I2SCB04414`, broche coupée, sans fraise, E-stop accessible) selon [docs/protocol/TEST_PROTOCOL_M4_1.md](docs/protocol/TEST_PROTOCOL_M4_1.md).

### Preuves terrain (`M4.1` — `LEVEL 2 — READ-ONLY LIVE`)

- `probe list` (`LEVEL 0`) : détection native des deux interfaces CP210x `0x10C4:0x83C4` sans pilote noyau : `ShopBotController0000000000000000001` (`V204ShopBot`, `bus=01 addr=1`) et `SpindleControl0000000000000000000001` (`bus=03 addr=1`).
- `probe read-only --live-read-only` (`103` sondages `0xE0` + `3` `0x80 40` répartis en 3 passes) : identité `PRSS052016I2S"(04414??? XXXXXX 0 212RBKMachines 3D`, `fw=222`, `OUT=0x00`, `XYZ=(0, 0, 0)` strictement immobiles, `caffeinate` actif, fermeture propre `IFC_ENABLE = 0`, zéro erreur USB.
- Basculements d’entrées confirmés en direct :
  - **Platine Z (`IN1`, masque `0x10`)** : `IN_lo` `0x1F (IN1=1) ↔ 0x0F (IN1=0)`.
  - **Bouton rouge Stop (`IN4`, masque `0x80`)** : `IN_lo` `0x1F (IN4=0) ↔ 0x9F (IN4=1)`.
- **`SpindleControl` (`COM7`, Modbus RTU `FC 0x03`, reg `0x0023`)** : **`12 007 tr/min`** lu en direct sans écriture.
- **Retour nominal Windows SB3** : les deux câbles rebranchés sur Windows, connexion SB3 + Spindle Control confirmée nominale par l’opérateur (`A-017` clôturée, `R-005` → `livree`).

### Choix (`M4.2` / `R-023`)

- Rédaction de [docs/protocol/V2XX_VIABILITY_ASSESSMENT.md](docs/protocol/V2XX_VIABILITY_ASSESSMENT.md) et de [docs/adr/ADR-0002-strategie-controleur-v2xx.md](docs/adr/ADR-0002-strategie-controleur-v2xx.md) recommandant l’**Issue A** (pilotage direct V2xx + `SpindleControl` depuis macOS/Windows via `nusb` CP210x espace utilisateur), avec mise à jour de cohérence dans [docs/SAFETY.md](docs/SAFETY.md) (`LEVEL 2`) et [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- Passage de `R-023` à `a-tester` et création de l’action de décision `A-024`.

### Non fait

- Aucune écriture (`LEVEL 3` / `M10`) ni mouvement (`LEVEL 4` / `M11`) avant validation explicite de `ADR-0002` (`A-024`).


## 2026-12-03 — Validation de `M4.2` (`ADR-0002` Issue A), `M10` (`LEVEL 3`) et `M11` (`LEVEL 4`) sur ShopBot PRS réelle

### Entrées

- Accord explicite de l’utilisateur approuvant `M4.2` (`ADR-0002` Issue A, clôture `A-024`), autorisant `LEVEL 3` pour `M10` (`R-014`), puis validant `M10` et autorisant `LEVEL 4` pour `M11` (`R-015`) en séance atelier réelle depuis macOS.

### Preuves terrain `M10` (`R-014` — `LEVEL 3 — CONTROLLED NON-MOTION WRITE`)

- Harnais dédié [crates/fabsbp-protocol/src/live_non_motion.rs](crates/fabsbp-protocol/src/live_non_motion.rs), CLI `fabsbp probe non-motion --live-non-motion` et protocole [docs/protocol/TEST_PROTOCOL_M10.md](docs/protocol/TEST_PROTOCOL_M10.md) (zéro commande `0xF0` ni bloc de mouvement possible structurellement).
- Essai réel sur `V2xxController` (`ShopBotController0000000000000000001`, `fw=222`) :
  - Configuration taille de bloc `0xF9` (`191` octets utiles → blocs `192 B`) : **OK**.
  - Écriture registres `0x81` `[0, 0, 0] → [72, 72, 90]`, relecture `ST50` exacte `[72, 72, 90]`, puis restauration obligatoire `[0, 0, 0]` relue exactement : **exact = true**, zéro mouvement physique ni clic relais confirmé par l’opérateur.
  - Tenue de liaison `0xE0` (`40` + `10` sondages, `caffeinate` actif) : latence min/moy/max = **`0,94 / 1,06 / 1,17 ms`**, positions strictement stables, **`OUT = 0x00`**.
  - `SpindleControl` (`COM7`, optionnel) : variateur VFD hors tension après coupure Stop / clé OFF (timeout sans écriture) — essai optionnel ignoré sans incident ; `M10` validé par l’opérateur (`R-014` → `livree`).

### Preuves terrain `M11` (`R-015` — `LEVEL 4 — CONSTRAINED MOTION`)

- Vérification préalable sur les captures `M2` (`03-jogs-air.pcapng`, `04-sbp-air-nominal.pcapng`, `05-pause-reprise-abandon.pcapng`) confirmant la séquence exacte : `0xF9` (`191`) → `ST50` → CP210x `PURGE RX FIFO` (`0x12 / 0x0008`) → blocs `192 B` (`ACK6` par bloc) → attente du **`ST50` non sollicité d’achèvement** émis par le V2xx à la fin de `0x78` → confirmation repos `0xE0` (`ST50[3..5] = 00 00 00`).
- Harnais borné [crates/fabsbp-protocol/src/live_constrained_motion.rs](crates/fabsbp-protocol/src/live_constrained_motion.rs), CLI `fabsbp probe constrained-motion --live-constrained-motion --yes` et protocole [docs/protocol/TEST_PROTOCOL_M11.md](docs/protocol/TEST_PROTOCOL_M11.md) : mono-axe uniquement, `0,1..=5,0 mm`, `3,5..=10,0 mm/s`, zéro `0xF0` ni Modbus, revérification checksum + décodage `±0 pas` avant USB, refus pré-vol si `OUT != 0` ou `IN4` Stop actif, journalisation JSONL.
- **9/9 déplacements réels `PASS` à `5,0 mm/s`**, exacts à **`±0 pas`** sur `ST50`, `OUT = 0x00` en continu, sens physiques confirmés par l’opérateur :
  - `X +1,00 mm` (`+72 pas`, `206 ms`), `X +5,00 mm` (`+361 pas`, `1007 ms`), `X -5,00 mm` (`-361 pas`, `1001 ms`),
  - `Y +5,00 mm` (`+361 pas`, `1001 ms`), `Y -5,00 mm` (`-361 pas`, `1001 ms`),
  - `Z +5,00 mm` (**montée `+Z` en premier**, `+451 pas`, `1001 ms`), `Z -5,00 mm` (`-451 pas`, `1001 ms`),
  - `X +5,00 mm --controlled-stop` (décélération propre `0x78` mi-course à **`+205 pas` / `+2,840 mm`**, `585 ms`, `±0 pas`), puis retour `X -2,84 mm` (`-205 pas`, `570 ms`) exactement à `[0, 0, 0]`.

### Vérification

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo test --workspace` (**42/42 verts**, dont tests fail-closed `LEVEL 3` et bornes `LEVEL 4` avant USB).
- `fabboard roadmap set R-014/R-015 --statut livree`, `fabboard roadmap render`, `fabboard roadmap lint`, `fabboard doctor .` conformes.

### Non fait

- Branchement du pilote V2xx réel dans `fabsbp-daemon` et l’application bureau macOS (`M12.1` / `R-016`, `LEVEL 5 — MANUAL MOTION`).
- Contrôle final de retour nominal sous Windows SB3 à faire à la fin de la séance atelier.


## 2026-12-03 — `M12.1` (`R-016`) validé sur ShopBot PRS réelle depuis l’application bureau macOS (`LEVEL 5`)

### Entrées

- Validation utilisateur de `M11` (`4e53eb8` poussé sur `origin/research/v2xx-protocol`) et autorisation explicite de `LEVEL 5 — MANUAL MOTION` pour `M12.1` (`R-016`).

### Choix & corrections terrain en direct

- **Pilote persistant V2xx `LEVEL 5`** ([crates/fabsbp-protocol/src/live_manual.rs](crates/fabsbp-protocol/src/live_manual.rs)) : thread dédié (`nusb` CP210x + `caffeinate`), sondage `ST50` ~`10 Hz`, générateur de rampes trapézoïdales douces (`350 mm/s²`, jusqu’à `90 mm/s` XY / `40 mm/s` Z, vérifiées `±0 pas` avant USB), arrêt contrôlé `0x78` non bloquant sur relâchement / `window.blur` / `Stop` / `IN4`, et impossibilité structurelle d’émettre `0xF0` ou Modbus (`OUT == 0x00`).
- **Correction empirique clé sur le jog `Continu`** : premier essai avec blocs partiels (`80` pas + `0x00` de bourrage avant `0x78`) provoquant des à-coups (le V2xx exécute chaque `0x00` avant `0x78` comme un tic d’attente) ; corrigé par remplissage intégral `191/191` octets de chaque bloc non-final avec `2–3` blocs en file (`free_slots` ~`5..6`) → jog continu **100 % fluide** confirmé par l’opérateur jusqu’à `85 mm/s`.
- **Intégration démon & UI bureau** ([crates/fabsbp-daemon/src/live_bridge.rs](crates/fabsbp-daemon/src/live_bridge.rs), [AppBar.svelte](ui/src/components/AppBar.svelte), [JogPad.svelte](ui/src/components/JogPad.svelte), [GoToCoordinates.svelte](ui/src/components/GoToCoordinates.svelte), [ManualZeroPanel.svelte](ui/src/components/ManualZeroPanel.svelte)) : démarrage toujours en Simulation, bascule explicite `V2xx LIVE · L5`, pas `0,1/1/10/50 mm` + `Continu`, vitesses `10/25/50/85 mm/s`, synchronisation temps réel pure `$derived` des champs `GoToCoordinates` avec aperçu `ΔX · ΔY · ΔZ` et blocage hors bornes, et pose manuelle séparée de `X0`, `Y0` et `Z0`.

### Vérification

- Essais réels validés par l’opérateur dans l’app bureau macOS (`M12.1` → `livree`) : jog pas-à-pas, jog continu fluide, vitesses `10–85 mm/s`, `GoToCoordinates` synchronisé + `SafeZ` + refus hors limites, `X0`/`Y0`/`Z0` manuels séparés, `OUT = 0x00`.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo test --workspace` (**43/43 verts**), `cd ui && npm run check && npm run build` (0 erreur/avertissement), `fabboard roadmap lint` conforme.

### Non fait

- Référencement machine XY motorisé (`IN2`/`IN3`) et double palpage Z sur platine `3,2 mm` (`IN1`) (`M12.2` / `R-026`, prochain jalon).
- Retour nominal Windows SB3 à confirmer à la fin de la séance atelier.


## 2026-12-03 — `M12.2` (`R-026`) validé sur ShopBot PRS réelle : référencement XY `IN2`/`IN3` et double palpage Z `IN1`

### Entrées

- Validation utilisateur de `M12.1` (`8090deb`) et vérification des captures `M2` (`02-entrees-statut-16h40.pcapng` et `07-xy0.pcapng`) confirmant la trame de terminaison exacte `[0x00..., 0x78, 0x78]` envoyée par l’hôte dès que `ACK6[2]` reflète le déclenchement capteur matériel `0x40`.

### Choix & corrections terrain

- **Protocole d’arrêt matériel sur entrée (`0x40`)** dans [crates/fabsbp-protocol/src/live_manual.rs](crates/fabsbp-protocol/src/live_manual.rs) :
  - Primitives `execute_seek_until_input`, `execute_home_xy` (`IN2` X offset `-94 pas` / `IN3` Y offset `-72 pas`, recul `25,4 mm`, passe lente `8 mm/s`, retour `0,00 mm`) et `execute_probe_z` (blocs `128 B`, `IN1` actif bas, double touche `5 mm/s` + `3,5 mm/s`, contrôle automatique de répétabilité `< 0,20 mm`, écriture `0x81` `3,20 mm`, remontée `SafeZ = 25,40 mm`).
  - Blocage *fail-closed* avant départ si `IN1` déjà en contact, `IN2`/`IN3` déjà actif, `IN4` Stop actif ou `OUT != 0x00`.
- **Correction critique d’ancrage Z & garde plateau** ([live_bridge.rs](crates/fabsbp-daemon/src/live_bridge.rs), [GoToCoordinates.svelte](ui/src/components/GoToCoordinates.svelte)) :
  - `Définir Z0 (manuel)` écrit désormais directement `0` dans le compteur matériel Z (`0x81`, sans toucher X/Y) et remet `work_origin_machine_mm.z = 0.0` (source unique de vérité `effective_work_origin()` partagée entre affichage et `GoTo`), éliminant tout décalage résiduel après un palpage Z.
  - Ajout d’une **butée logicielle plateau Z >= 0** côté démon quand `Z0` est posé sur `Plateau / martyr`.
  - Un `GoTo` uniquement sur Z ne fait plus de détour inutile par `Z sécurité` (réservé aux déplacements où X ou Y bouge).
- **Allègement ergonomique validé par l’opérateur** ([ManualZeroPanel.svelte](ui/src/components/ManualZeroPanel.svelte), [App.svelte](ui/src/App.svelte), [AppBar.svelte](ui/src/components/AppBar.svelte)) :
  - Panneau gauche allégé (retrait des sous-titres et liens répétés), état des capteurs `IN1`–`IN4` déplacé dans la section **`Expert`** du panneau droit, bouton `V2xx LIVE · L5` stabilisé (`white-space: nowrap`) et retrait de la mention `Maquette M7B` dans l’application bureau.

### Vérification

- Essais réels validés par l’opérateur sur la ShopBot PRS (`M12.2` → `livree`) : référencement XY double passe, `Z0` manuel, double palpage Z sur platine `3,2 mm`, `GoTo` Z direct et sécurité plateau, `OUT = 0x00`.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo test --workspace` (**43/43 verts**), `cd ui && npm run check && npm run build` (0 erreur/avertissement), `fabboard roadmap lint` & `fabboard doctor .` conformes.

### Non fait

- Exécution automatique `.sbp` à vide sans broche (`M13` / `R-017`, `LEVEL 6`).
- Contrôle final de retour nominal sous Windows SB3 en fin de séance atelier.


## 2026-12-03 — `M13` (`R-017`) validé sur ShopBot PRS réelle : exécution automatique `.sbp` à vide (`LEVEL 6`)

### Entrées

- Validation utilisateur de `M12.2` (`18cc358` poussé sur `origin/research/v2xx-protocol`) et autorisation explicite de `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`OUT == 0x00`, broche OFF, sans fraise, `Z0` haut en l’air).

### Choix & découvertes terrain majeures

- **Exécuteur `LEVEL 6` à vide** ([crates/fabsbp-protocol/src/live_dry_run.rs](crates/fabsbp-protocol/src/live_dry_run.rs), [crates/fabsbp-daemon/src/live_bridge.rs](crates/fabsbp-daemon/src/live_bridge.rs), [AppBar.svelte](ui/src/components/AppBar.svelte)) :
  - Déverrouillage explicite `V2xx LIVE · L6` depuis le menu `V2xx` (connexion toujours en `LEVEL 5` par défaut) ; impossibilité structurelle d’émettre `0xF0` ou Modbus broche, toutes les intentions `C6`/`TR`/`SO` étant comptabilisées comme inhibées et journalisées en NDJSON.
  - Prise en charge complète : linéaires rapides/usinage, arcs `CG`, `PAUSE`, `Feed override` live, `Pause` (`0x78` + `SafeZ`) / `Reprendre` (`±0 pas`), `Stop / Abandon` (`0x78` + `SafeZ` + `0xC0`), et protection `WindowBlurStopJog` ne coupant plus un job automatique `LEVEL 6` lors d’un changement de focus fenêtre.
- **Chaînage continu look-ahead (`encode_continuous_polyline`)** : découverte sur `trophee.sbp` (cercle tessellé par PartWorks en ~60 cordes `M3` de 5 mm) ; les segments consécutifs à angle doux (`< 81°`) sont désormais enchaînés dans un unique flux continu `192 B` sans arrêt `0x78` intermédiaire, avec profil de vitesse par anticipation (`320 mm/s²`) et vérification `±0 pas` avant USB.
- **Découverte protocole confirmée — interpolation sous-pas matérielle V2xx (`0x03 <phase>` / `0x05 <phase>`)** ([docs/protocol/V2XX_WIRE_FORMAT.md](docs/protocol/V2XX_WIRE_FORMAT.md), [crates/fabsbp-protocol/src/live_manual.rs](crates/fabsbp-protocol/src/live_manual.rs)) :
  - Analyse des `6 456 B` de l’arc `CG` dans `04-sbp-air-nominal.pcapng` : confirmation à `±0 pas` (`833 × 0x03`, `798 × 0x05`, `sub_byte ∈ 0x04..=0xFE`, `0x06` simultané aux bornes) et rampes lissées à chaque pas.
  - Implémenté dans `push_interpolated_segment_steps` (partagé entre linéaires, polylignes et arcs `CG`), réduisant de 99,6 % la gigue de l’axe secondaire. Comparaison spectrale de `video-sb3.mp4` vs `video-fabsbp.mp4` confirmant une acoustique identique à SB3 (résonance mi-bande `200–270 Hz` / `600–720 Hz` propre aux pas-à-pas à vide).
- **Suivi temps réel 2D & 3D fluide** ([ToolpathViewport3D.svelte](ui/src/components/ToolpathViewport3D.svelte), [daemonClient.svelte.ts](ui/src/lib/daemonClient.svelte.ts)) :
  - Correction du décodeur cumulatif multi-blocs (`compute_cumulative_block_steps`) qui réinitialisait la direction à `+X` sur les blocs `1..N` lors d’un retour en `-X` ; ajout d’un rafraîchissement live à `12,5 Hz`, d’un lissage 60 FPS du cône outil dans `animate()` et de `frustumCulled = false` sur les couches `LineSegments`.

### Vérification

- Essais réels validés par l’opérateur sur la ShopBot PRS ([TEST_PROTOCOL_M13.md](docs/protocol/TEST_PROTOCOL_M13.md), `M13` → `livree`) : `test-air-m2.sbp` (carré + arc `CG` + `Feed override` + `Pause/Reprendre`) et `trophee.sbp` (rainure + cercle 60 cordes fluide + inhibition `OUT == 0x00` + vue 3D fluide).
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 avertissement), `cargo test --workspace` (**45/45 verts**), `cd ui && npm run check && npm run build` (0 erreur/avertissement), `fabboard roadmap lint` & `fabboard doctor .` conformes.

### Non fait

- Campagne de reprise réelle après incident sans coupe (`M14` / `R-018`, prochain jalon).
- Qualification broche HSD & sorties (`M15` / `R-019`, `LEVEL 7`).
- Contrôle final de retour nominal sous Windows SB3 en fin de séance atelier.

## 2026-12-04 — Confirmations avant palpage Z et départ du programme

Le sélecteur brut/martyr prépare la prochaine opération de Z0. Le palpage exige une confirmation de la cale, de la pince et de la surface observée. Le départ exige la confirmation des protections et de l’accès à l’arrêt d’urgence pour le fichier affiché. Les tests hors ligne exercent l’annulation et les commandes envoyées à une passerelle Tauri simulée. La vérification visuelle sur le poste est ouverte dans [A-032](roadmap/actions/A-032-essayer-les-confirmations-de-palpage-et-de.md).

## 2026-12-06 — Préparation complète de la campagne `M14` (reprise sans usinage, `LEVEL 6`)

- **Pause + jog manuel + ré-entrée en mode réel `LEVEL 6`** (`fabsbp-protocol` + `fabsbp-daemon` + `JogPad.svelte`) : le jog pas-à-pas borné est autorisé pendant une pause confirmée (`Continu` désactivé), journalise `ManualInterventionDuringPause`, verrouille strictement `Reprendre` et impose `Préparer la ré-entrée (SafeZ → XY)` vérifié par `ST50` avant de redescendre `Z` et continuer (`±0 pas`).
- **Perte USB, journal durable et reprise guidée `LEVEL 6`** : dégradation immédiate de la confiance physique sur perte USB / `IN4` / défaut, journalisation `ControllerLost`, inspection automatique du dernier journal interrompu (`InspectInterruptedJournal` / `DismissInterruptedJournal`), refus explicite non contournable en cas de divergence SHA-256 du `.sbp`, du profil ou du contour (`recovery_refusal_reason`), et construction de job de reprise guidée (`SafeZ → XY → Z`, zéro rejeu de hooks `C2`/`C3`/`C9`).
- **Validation hors ligne & protocole atelier** : 94/94 tests Rust (dont 3 nouveaux tests d’intégration `m14_recovery_preparation`) et 12/12 tests Svelte verts ; protocole atelier rédigé dans [docs/protocol/TEST_PROTOCOL_M14.md](docs/protocol/TEST_PROTOCOL_M14.md) et action d’essai ouverte dans [A-033](roadmap/actions/A-033-executer-la-campagne-m14-de-reprise-en-air.md). La qualification matérielle sur la ShopBot PRS reste à exécuter par l’opérateur.

## 2026-12-06 — Sonde `COM7` lecture seule (`M15` Phase 0) et repères XY mémorisés (`R-029`)

- **Préparation hors ligne `M15` (`R-019`)** : ajout de `probe spindle-scan --live-read-only` (`LEVEL 2` strictement lecture seule `FC 0x03`, zéro écriture) dans `fabsbp-protocol` et `fabsbp-cli` pour cartographier les registres Modbus du variateur VFD (état `RUN`, vitesse réelle, courant/charge moteur, défauts), ajout de `evaluate_spindle_start_guard` (détection broche immobile / clé broche sur `OFF` et défaut VFD) testé sur `FakeSpindleModbus` (`m15_spindle_offline`), et rédaction du protocole [docs/protocol/TEST_PROTOCOL_M15.md](docs/protocol/TEST_PROTOCOL_M15.md) (`LEVEL 7` toujours verrouillé jusqu’à validation `M14`).
- **Repères XY mémorisés (`R-029`)** : stockage JSON atomique durable côté démon (`crates/fabsbp-daemon/src/work_origins.rs`), requêtes IPC `save_work_origin_preset` / `apply_work_origin_preset` / `delete_work_origin_preset` imposant `XY` référencé (`IN2`/`IN3`) sans jamais restaurer ni valider `Z0`, et encart compact **Repères XY mémorisés** dans [ManualZeroPanel.svelte](ui/src/components/ManualZeroPanel.svelte) (tests `r029_work_origin_presets` + `ui/tests/cockpit.test.mjs`, action d’essai [A-034](roadmap/actions/A-034-tester-les-origines-de-travail-memorisees-r-029.md)).

## 2026-12-06 — Implémentation `M15` (`R-019`, `LEVEL 7` broche HSD & sorties, verrouillé par défaut)

- **Pilote `LEVEL 7` (`fabsbp-protocol` + `fabsbp-daemon`)** : nouveau module `live_spindle.rs` (`set_and_verify_spindle_rpm` + `read_and_verify_spindle_rpm` sur `COM7` avec bornage `[min_rpm..=max_rpm]` et relecture obligatoire `0x0023`), contrôle `0xF0` (`OUT1`/`OUT4` + miroir `ST50[49]`) dans `live_manual.rs` et `live_dry_run.rs` avec coupure garantie à `0x00` sur `Pause`, `Abort`, `Stop`, `IN4`, déconnexion ou fin de tâche, et relance broche + `spindle_warmup_s` avant descente `Z` en reprise.
- **Sécurité par défaut & UI (`AppBar`, `TrustStrip`, `MotionConfirmation`)** : `LEVEL 7` reste strictement verrouillé à la connexion (`OUT == 0x00` garanti en `LEVEL 5/6` pour `M14`) ; le déverrouillage explicite dans le menu V2xx débloque le bouton manuel **Broche** (confirmation obligatoire avec RPM, zone dégagée, EPI, arrêt d’urgence et clé broche `ON`, coupure immédiate sans modale), bascule la case clé broche du départ programme sur `ON`, et refuse toute sortie aspiration `placeholder` non confirmée. Action atelier ouverte dans [A-035](roadmap/actions/A-035-executer-la-qualification-m15-broche-hsd.md) (à exécuter uniquement après `M14` / `A-033`).

## 2026-12-06 — Corrections d’audit `AUD-001` à `AUD-009` (M14, M15 et R-029)

- **Protocole & worker `LEVEL 6`/`LEVEL 7` (`AUD-001`, `AUD-002`, `AUD-003`)** : introduction du trait `V2xxByteLink` + `SpindleRpmPort` permettant de tester le vrai worker `LiveV2xxManualSession` + `execute_dry_run_job` sur faux transport filaire ; contrat de masque de sorties `allowed_outputs_mask` (`0x00` en `LEVEL 6`, `OUT1|OUT4 = 0x09` en `LEVEL 7`) transmis à `prepare_stream_192`, aux contrôles post-bloc et à la replongée Z post-pause ; désarmement `0xF0 00 00` garanti sur toute sortie en défaut avec état explicite `OutputsDisarmState` (`confirmed_off` / `active` / `disarming` / `unconfirmed_unknown`) ; Stop général prioritaire coupant la broche manuelle même au repos (`disarm_outputs_flag` + `DisarmAllOutputs`), coupure partielle atomique `clear_output_bits` préservant l’aspiration active, et sondage `IN4` pendant les temporisations `Dwell` ; porte atomique `spindle_outputs_allowed` empêchant toute activation tardive après reverrouillage `LEVEL 7`, vérification stricte du retour `clear_all_outputs()`, et confirmation explicite de qualification pour ouvrir `LEVEL 7`.
- **Reprise `M14` (`AUD-004`, `AUD-005`, `AUD-006`)** : contrôle complet de l’enveloppe Z machine sur dégagement `SafeZ`, point de ré-entrée et chaque étape restante (refuse `174,4 mm > 152,4 mm` tout en acceptant un `Z` travail négatif valide en coordonnées machine) ; mouvements préparatoires de reprise séparés dans `LiveDryRunStep::ReentryMove` + `LiveJobEvent::RecoveryReentryStepCompleted` (n’avancent jamais `EventConfirmed` ni le curseur `.sbp`, et le journal de reprise hérite explicitement du dernier événement confirmé) ; filtrage de provenance `JournalProvenanceFilter` (`LiveHardwareOnly` vs `SimulationOnly`) empêchant un journal simulé `LEVEL 0` d’alimenter la reprise machine.
- **UI broche & repères XY (`AUD-007`, `AUD-008`, `AUD-009`)** : mode effectif explicite (`simulation`, `live_dry_run_l6`, `guided_recovery_l6`, `live_spindle_l7`) dans `MotionConfirmation` et `AppBar`/`App`, pastille broche strictement honnête (`OUT1 ON · <rpm> tr/min (non mesuré)`, `OUT1 OFF (arrêt non mesuré)`, `coupure non confirmée !`), appel effectif de `evaluate_spindle_start_guard` dans `live_spindle.rs` ; bouton unique et univoque « Vérifier l’origine active » exigeant `Z0` valide ; provenance (`live_machine` / `simulated` / `legacy_unverified`) + profil sur chaque repère XY, publication mémoire uniquement après écriture atomique réussie, signalement explicite d’un JSON corrompu sans écrasement silencieux, et refus de restaurer un repère simulé sur la machine réelle. Vérification complète : **106/106 tests Rust**, **15/15 tests Svelte**, `clippy -D warnings`, Tauri, `svelte-check`, Vite build et `fabboard` verts.

## 2026-12-06 — Durcissement de la seconde passe d’audit (Actions 1 à 10 sur M14, M15 et R-029)

- **Priorité Stop, expiration stricte et bits de sortie isolés (`Actions 1, 2, 3`)** : ajout d’un compteur monotone `stop_epoch` dans `LiveStopHandle` et re-vérification de `stop_flag`, `pause_flag`, `spindle_outputs_allowed` et `IN4` après retour `COM7` avant toute trame `0xF0` ON (zéro mise en marche broche après un Stop reçu pendant `COM7`) ; annulation immédiate sur expiration du délai appelant (`deadline` + `cancelled`) interdisant l’exécution d’une commande de sortie expirée après la fin d’un job ; nouvelle commande `SetOutputBits` relisant un `ST50` frais avant d’appliquer uniquement le masque du relais demandé (l’aspiration ne peut plus recopier ni réactiver `OUT1|OUT4`).
- **Surveillance broche, perte USB au repos et Pause en montée en régime (`Actions 4, 5, 6`)** : ajout de `required_outputs_mask` dans `prepare_stream_192`, `execute_move_segments_with_outputs`, `stream_blocks_interruptible` et la replongée Z post-pause pour rejeter toute perte des sorties broche (`ST50[49] == 0`) avant/pendant une passe active tout en laissant passer les déplacements légitimes broche coupée (`C6`/`C7`, `LEVEL 6`) ; tentative défensive `0xF0 00 00` sur erreur de lecture `0xE0` au repos lorsque des sorties étaient actives (état `ConfirmedOff` ou `UnconfirmedUnknown` selon la réponse) ; prise en compte immédiate de `Pause` pendant `spindle_warmup_s` (coupure `0x00` immédiate et relance propre sur `Reprendre`).
- **Interface, repères XY et contrat `LEVEL 6` (`Actions 7, 8, 9, 10`)** : `controllerConnected` aligné strictement sur `controller_state.connection === 'ConnectedActive'` et libellé L7 déverrouillé remplacé par « Sorties L7 déverrouillées » / « L7 outputs unlocked » ; identifiants de repères XY partitionnés par provenance (`live-<slug>` / `sim-<slug>` / `legacy-<slug>`) afin de ne jamais écraser un repère machine depuis la simulation ; confirmation explicite (`confirm_unverified_or_other_profile` + modale `apply_preset`) requise pour restaurer un repère ancien non qualifié ou issu d’un autre profil ; alignement de [docs/protocol/TEST_PROTOCOL_M14.md](docs/protocol/TEST_PROTOCOL_M14.md) et `live_dry_run.rs` sur le désarmement défensif `0xF0 00 00` en cas d’arrêt/défaut/déconnexion `LEVEL 6`. Vérification complète : **114/114 tests Rust**, **15/15 tests Svelte**, `cargo fmt --check`, `clippy -D warnings`, vérification Tauri, `svelte-check`, Vite build et `fabboard` verts.

## 2026-12-06 — Clôture des 5 points résiduels de la troisième passe d’audit (sorties M15 & migration R-029)

- **Activation sans réponse & commandes en vol (`Points 1 & 2`)** : passage immédiat à `OutputsDisarmState::UnconfirmedUnknown` avant toute transmission `0xF0` non nulle (`SetOutputs`, `SetOutputBits`, `set_spindle_outputs_checked`), tentative immédiate de désarmement `0xF0 00 00` sur perte de réponse ou d’échec de sondage au repos dès lors que l’état n’est pas `ConfirmedOff` (`ConfirmedOff` réservé à un `ST50[49] == 0x00` frais) ; machine d’état atomique `QUEUED -> CANCELLED_BEFORE_TX / IN_FLIGHT` distinguant une demande annulée avant l’USB d’une commande déjà transmise (« confirmation en attente / état inconnu jusqu’à relecture ST50 ») dont la réponse tardive met immédiatement à jour la télémétrie.
- **Reverrouillage `LEVEL 7` & déconnexion non confirmée (`Points 3 & 4`)** : re-vérification de `spindle_outputs_allowed` juste après le dernier `ST50` précédant `0xF0` ON, pendant la montée en régime, entre étapes et pendant le streaming ; interruption immédiate de tout job actif lors du reverrouillage démon (`set_spindle_outputs_unlocked(false)` / `set_dry_run_unlocked(false)`) ; mémorisation persistante (`latched_outputs_disarm_state`) côté `MachineDaemon` et affichage conservé même déconnecté dans `App.svelte` / `TrustStrip.svelte` tant qu’un `ST50` frais n’a pas confirmé `OUT = 0x00`.
- **Migration sans collision des anciens repères XY (`Point 5`)** : préfixes d’identifiant non collisionnables `live::` / `sim::` / `legacy::` (`::` jamais produit par `slugify_id`) et appariement par `(slug(name), provenance compatible)` empêchant un repère simulé `Gabarit` d’écraser un ancien repère réel `Sim Gabarit` (`sim-gabarit`) et migrant un ancien `Gabarit` réel en place sans doublon. Vérification complète : **120/120 tests Rust**, **15/15 tests Svelte**, `cargo fmt --check`, `clippy -D warnings`, Tauri, `svelte-check`, Vite build et `fabboard` verts.

## 2026-12-06 — Déconnexion V2xx et retours du bouton Aspiration

- Reproduit sur faux contrôleur le cas d’une dernière lecture à `0x09` après un zéro confirmé. Le pilote conserve désormais cette lecture et le démon garde l’alerte après la fermeture de la session. Une perte de liaison sans confirmation finale donne aussi lieu à une alerte.
- Le poste de conduite relaie cette alerte dès la déconnexion. Il affiche également le motif d’un refus de la commande Aspiration, à la mise en marche comme à l’arrêt. Les tests exercent les messages effectivement présentés à l’opérateur.
- Vérification hors ligne sur faux transport et passerelle Tauri simulée. Les essais physiques M15 relèvent toujours de l’action `A-035`. [Cas et commandes](docs/TESTING.md#déconnexion-et-aspiration-m15-hors-ligne)

## 2026-12-06 — Validation des spécifications de la palette et de la télécommande

L’opérateur a retenu l’état et les alertes dans les deux modes de la palette, avec le diagnostic détaillé en mode Expert. Pour la télécommande, il a choisi le jog par petits pas et par appui maintenu. Il a validé les deux fiches du jalon M9. [Palette clavier R-028](roadmap/items/R-028-palette-de-commandes-clavier-k-et-outils-de.md) · [Télécommande mobile R-031](roadmap/items/R-031-telecommande-web-mobile-telephone-tablette.md)


## 2026-12-07 — Développement et audit indépendant de `R-028` (palette `⌘K` & debug) et `R-031` (télécommande mobile HTTPS)

- **Palette clavier `⌘K` et export diagnostic (`R-028`)** ([crates/fabsbp-protocol/src/v2xx.rs](crates/fabsbp-protocol/src/v2xx.rs), [crates/fabsbp-daemon/src/lib.rs](crates/fabsbp-daemon/src/lib.rs), [CommandPalette.svelte](ui/src/components/CommandPalette.svelte), [commandPaletteModel.ts](ui/src/lib/commandPaletteModel.ts), [diagnosticExport.ts](ui/src/lib/diagnosticExport.ts)) :
  - Capture passive sans aucun échange USB supplémentaire de la dernière trame `ST50` brute (`raw_hex`, champs décodés, âge/fraîcheur), de la dernière relecture de consigne `COM7` (explicitement distinguée d’une rotation mesurée) et de l’occupation des 8 emplacements du tampon V2xx dans `V2xxDiagnosticSnapshotDto`.
  - Palette non modale `⌘K` / `Ctrl+K` laissant la colonne droite (`Pause` et `Stop` de [SafetyCluster.svelte](ui/src/components/SafetyCluster.svelte)) libre et cliquable de `1024 px` au 4K, arrêtant tout jog maintenu à l’ouverture, cédant la priorité aux dialogues de confirmation ouverts, révélant les panneaux sans jamais activer de bouton même si `Entrée` reste maintenue (`tabindex="-1"` + garde `keyup`), filtrant strictement les diagnostics V2xx/export JSON au mode Expert, et nettoyant tout chemin personnel (`macOS`, `Linux`, `Windows` avec espaces) et secret de l’export JSON.
- **Télécommande web mobile HTTPS (`R-031`)** ([crates/fabsbp-daemon/src/remote_web.rs](crates/fabsbp-daemon/src/remote_web.rs), [crates/fabsbp-daemon/src/remote_mobile_html.rs](crates/fabsbp-daemon/src/remote_mobile_html.rs), [RemoteControlModal.svelte](ui/src/components/RemoteControlModal.svelte)) :
  - Service fermé par défaut (zéro port TCP avant ouverture explicite), autorité racine d’atelier durable (`rcgen` + `rustls`, exportable en `.pem`) et certificat feuille dynamique couvrant `localhost`, `127.0.0.1`, `::1` et toutes les interfaces IPv4 LAN détectées ; mot de passe temporaire haute entropie comparé en temps constant (jamais exposé dans l’URL, `DaemonSnapshot`, les journaux ou les exports), verrouillage anti-force brute (`429`), contrôle strict `Origin` + cookie `HttpOnly; Secure; SameSite=Strict` + en-tête `X-FabSBP-CSRF`, un seul mobile appairé (`409` au second) et reprise de main locale immédiate au poste.
  - Interface mobile embarquée hors ligne FR/EN synchronisée dynamiquement avec la langue et les unités du poste : verrouillage sur télémétrie périmée (`> 1,5 s`), jog par pas idempotent (`request_nonce`), jog continu sous bail monotone de `450 ms` (en simulation comme sur machine, avec annulation anti-course `< 1 RTT` par `gesture_id` et arrêt garanti par chemin rapide + mutex), palpage Z `R-041` complet (`Dessus du brut` / `Martyr`, contrôles cale + pince + surface observée, empreinte de contexte et interruption automatique sans publication de `Z0` sur perte Wi-Fi/verrouillage écran/révocation), et barre permanente `Pause` / `Stop` non masquée par la modale de palpage.
- Les deux fiches sont au statut `a-tester`. Les vérifications opérateur sont suivies dans [A-036](roadmap/actions/A-036-essayer-la-palette-clavier-k-et-l-export.md), [A-037](roadmap/actions/A-037-essayer-le-jog-mobile-par-pas-maintien-et-la.md) et [A-038](roadmap/actions/A-038-tester-le-palpage-z-mobile-et-pause-stop-sur-un.md).

## 2026-12-07 — Corrections de la palette et de la télécommande après revue

Le démon vérifie la fraîcheur de ST50 et la génération de commande avant d’admettre un geste mobile. Le poste peut reprendre la main, y compris lorsqu’une commande du téléphone attend le démon. Le Stop explicite et la fermeture d’une session d’observation ont désormais des effets distincts. Chaque session écoute sur une seule adresse IPv4 sélectionnée au poste. Sa révocation invalide le mot de passe.

La palette bloque le jog clavier quel que soit le focus. La fenêtre Wi-Fi donne accès aux commandes du poste pendant le programme. Une préférence de langue ou d’unité est transmise sur changement. L’occupation du tampon reste inconnue jusqu’à une observation ACK6 exploitable.

Les tests HTTPS exigent désormais une ouverture de socket réussie. La passe du jour vérifie le certificat et la négociation TLS en mémoire. Les essais avec un port ouvert et les essais opérateur sur téléphone restent à effectuer. [Résultats](STATUS.md) · [Commandes de vérification](docs/TESTING.md#palette-clavier-et-télécommande-mobile-r-028-et-r-031)
