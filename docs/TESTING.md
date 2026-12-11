# Stratégie de test et de validation

> **État actuel (`M13` / `R-017` + `INT-AUDIT-01`..`03`)** : le workspace Rust multi-crates (`Cargo.toml`, 7 crates, IPC v2), la passerelle bureau Tauri v2 (`ui/src-tauri/`) et l’interface Svelte 5 (`ui/`, `svelte-check` 0 erreur/avertissement) sont vérifiés en continu (`.github/workflows/ci.yml`), et la chaîne matérielle macOS est validée en direct sur la ShopBot PRS jusqu’à `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`OUT == 0x00`). La reprise matérielle (`M14`), la broche/sorties (`M15`, `LEVEL 7`) et l’usinage (`M16`–`M17`, `LEVEL 8`) restent à qualifier.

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
   - `npm test` dans `ui/` exerce les commandes du poste Svelte, la confirmation de pause, le guidage du Z0 à vide et la saisie des paramètres d’avance par dent.
   - Les tests des confirmations couvrent les surfaces brut et martyr, la cale et la pince, les EPI et l’arrêt d’urgence, l’annulation, le double clic et les changements de contexte. Une passerelle Tauri simulée vérifie quelles commandes partent effectivement. [Parcours à vérifier au clavier dans le simulateur](../roadmap/actions/A-032-essayer-les-confirmations-de-palpage-et-de.md)
   - `npm run check` (`svelte-check`, 0 erreur et 0 avertissement d’accessibilité) et `npm run build` dans `ui/`.
   - Revue des 7 scénarios sur la maquette interactive (`M7B`) puis en fenêtre native `Tauri v2` (`M9`) : zéro défilement vertical global à `1440×900` et `1280×800`, thèmes sombre et clair (WCAG AA >= 4.5:1), neutralisation des raccourcis quand un champ a le focus, arrêt sur `window.blur` en jog, aucune modale de confirmation sur `Pause`/`Stop`.
5. **Protocoles matériels supervisés par un opérateur humain (`M4.1`, `M10`–`M17`)**
   - Exécutés d’abord depuis **macOS** selon les niveaux d’autorité de [SAFETY.md](SAFETY.md), avec rapport factuel daté et vérification du retour nominal sur le PC Windows SB3.

### Carte des avances et contours V2xx

`cargo test -p fabsbp-daemon --test r033_r034_r035_motion_quality` compare la prévision aux temporisations des blocs V2xx décodés. Le témoin comprend deux mouvements séparés par un changement de régime, une pause et un profil à plafond Y réduit. Un second témoin conserve l’empreinte des blocs de la version historique `d60dd11` à 50, 100 et 150 % d’avance.

`cargo test -p fabsbp-protocol contour_hold_tests` exerce deux pauses à l’intérieur de cercles superposés et les coupures au milieu d’une instruction répartie sur deux paquets. Pour un contour interrompu, le pilote conserve le rang de la corde en cours et exige les coordonnées ST50 attendues avant de reprendre. La position ST50 provient du contrôleur. La qualification physique du nouveau comportement reste à effectuer en atelier.

### Déconnexion et aspiration (M15, hors ligne)

- `cargo test -p fabsbp-protocol --test m15_spindle_offline` part d’une lecture à zéro et simule trois issues à la dernière demande de coupure. Seule une réponse `ST50[49] == 0x00` confirme la coupure. Une réponse `0x09` ou un échec de transmission laisse la coupure non confirmée. Un autre cas couvre la perte de liaison au repos avant la déconnexion.
- `cargo test -p fabsbp-daemon --test m15_daemon_outputs` vérifie que le démon conserve l’alerte après la fermeture de session. Une tentative de reconnexion avec une sortie active la laisse en place. Une nouvelle session avec une lecture à zéro permet de la lever.
- `npm test` dans `ui/` vérifie les messages visibles avec une passerelle Tauri simulée. La déconnexion affiche l’alerte du démon et un refus de mise en marche ou d’arrêt de l’aspiration affiche son motif. Le message de succès en mode réel porte sur l’état de la sortie du contrôleur.

### Palette clavier et télécommande mobile (R-028 et R-031)

- `cargo test --locked --offline -p fabsbp-daemon --test r031_remote_web -- --skip loopback_` exerce les routes HTTP en mémoire, avec le simulateur et un faux pilote. Les cas couvrent le premier Stop, les requêtes retardées après reprise de main, le palpage interrompu, la révocation et la fermeture pendant un programme observé.
- `cargo test --locked --offline -p fabsbp-daemon --lib remote_web::tests` vérifie la négociation TLS en mémoire avec la racine d’atelier et l’exclusion d’un nouveau jog pendant le traitement d’un Stop, même si la session a déjà été fermée. `cargo test --locked --offline -p fabsbp-daemon --test r028_diagnostics_snapshot` contrôle les valeurs de diagnostic sur faux transport.
- `cargo test --locked --offline -p fabsbp-daemon --test r031_remote_web loopback_` teste l’authentification HTTPS, la lecture de l’état et la fermeture du port sur la boucle locale. Ces deux tests échouent explicitement si le système interdit l’ouverture du socket.
- `npm test` dans `ui/` exerce notamment le premier maintien sur téléphone, les réponses arrivant dans le désordre, la perte de fraîcheur et l’annulation du palpage par son identifiant de requête. Le script servi au téléphone s’exécute avec une horloge, un DOM et un transport HTTP simulés.
- Les essais opérateur en simulateur couvrent le focus de la palette après Tab, Pause et Stop pendant l’ouverture de la fenêtre Wi-Fi, ainsi que l’appui maintenu, le relâchement et le verrouillage d’écran sur téléphone. [A-036](../roadmap/actions/A-036-essayer-la-palette-clavier-k-et-l-export.md) · [A-037](../roadmap/actions/A-037-essayer-le-jog-mobile-par-pas-maintien-et-la.md) · [A-038](../roadmap/actions/A-038-tester-le-palpage-z-mobile-et-pause-stop-sur-un.md)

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
