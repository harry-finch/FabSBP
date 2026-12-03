# Stratégie de test et de validation

> **État actuel (`M13` / `R-017` + `INT-AUDIT-01` & `INT-AUDIT-02`)** : le workspace Rust multi-crates (`Cargo.toml`, 7 crates, 68 tests unitaires, IPC v2), la passerelle bureau Tauri v2 (`ui/src-tauri/`) et l’interface Svelte 5 (`ui/`, `svelte-check` 0 erreur/avertissement) sont vérifiés en continu (`.github/workflows/ci.yml`), et la chaîne matérielle macOS est validée en direct sur la ShopBot PRS jusqu’à `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`OUT == 0x00`). La reprise matérielle (`M14`), la broche/sorties (`M15`, `LEVEL 7`) et l’usinage (`M16`–`M17`, `LEVEL 8`) restent à qualifier.

## 1. Pyramide de vérification

FabSBP ne passe jamais directement d’un test logiciel à l’usinage. Chaque niveau complète le précédent sans le remplacer :

1. **Conformité documentaire et feuille de route (dès `M0`)**
   - `fabboard roadmap lint`, `fabboard skills status`, `fabboard doctor .`, `git status --short`.
2. **Tests unitaires et déterministes hors ligne (`M3.1`, `M5`, `M6`, `M7`, `M7A`)**
   - Qualité Rust : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
   - Invariants vérifiés : compilation déterministe de `.sbp` réels de l’atelier (`tests/fixtures/sbp/`), refus explicite des commandes inconnues/exclues, aller-retour TOML de `MachineProfile`, règles d’invalidation de `JobSetupState`, reconstruction de `ProgramState` et proposition de `RecoveryPlan` sur interruption synthétique.
3. **Rejeu de captures et injection de pannes sur faux contrôleur (`M3.2`, `M8`)**
   - Décodage déterministe des trames issues de `M2`.
   - Scénarios d’injection de pannes sur faux contrôleur : coupure USB, timeout, redémarrage UI/démon, arrêt/abandon, pause suivie d’un jog manuel, modification du fichier `.sbp` entre arrêt et reprise, perte de confiance XY ou Z.
4. **Validation ergonomique, accessibilité et sécurité clavier (`M7B`, `M9`–`M9A`)**
   - `npm run check` (`svelte-check`, 0 erreur et 0 avertissement d’accessibilité) et `npm run build` dans `ui/`.
   - Revue des 7 scénarios sur la maquette interactive (`M7B`) puis en fenêtre native `Tauri v2` (`M9`) : zéro défilement vertical global à `1440×900` et `1280×800`, thèmes sombre et clair (WCAG AA >= 4.5:1), neutralisation des raccourcis quand un champ a le focus, arrêt sur `window.blur` en jog, aucune modale de confirmation sur `Pause`/`Stop`.
5. **Protocoles matériels supervisés par un opérateur humain (`M4.1`, `M10`–`M17`)**
   - Exécutés d’abord depuis **macOS** selon les niveaux d’autorité de [SAFETY.md](SAFETY.md), avec rapport factuel daté et vérification du retour nominal sur le PC Windows SB3.

## 2. Classification obligatoire des preuves

Toute affirmation technique sur le matériel ShopBot, le protocole V2xx, la télémétrie ou la reprise doit indiquer sa source et son niveau de confiance :

| Classe | Sens |
| --- | --- |
| `CONFIRMED` | Observé directement dans une capture reproductible, une mesure physique supervisée ou un relevé matériel vérifié. |
| `STRONGLY_INFERRED` | Déduit de façon convergente de plusieurs observations ou sources techniques sans contre-exemple, mais pas encore isolé seul. |
| `HYPOTHESIS` | Explication plausible servant uniquement à concevoir une vérification ; **interdite** comme vérité dans le pilote. |
| `UNKNOWN` | Information manquante à ce stade, listée explicitement dans les questions ouvertes. |

## 3. Règle de livraison

Un élément de la feuille de route n’est jamais passé à `livree` sur la seule base de tests automatiques : il passe à `a-tester` accompagné des actions FabBoard correspondant à ses « Vérifications de l’utilisateur », et attend le retour explicite de l’utilisateur.
