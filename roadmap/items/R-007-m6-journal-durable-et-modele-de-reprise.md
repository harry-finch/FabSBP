---
id: R-007
titre: "M6 — Journal durable et modèle de reprise"
resume: "Mettre en place le journal d’exécution durable, les jalons, la gestion de la confiance physique et la génération d’un plan de reprise sûr."
statut: livree
jalon: M6
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Fournir dans `crates/fabsbp-journal` un journal d’exécution durable résistant aux coupures, des jalons explicites et un planificateur de reprise (`RecoveryPlan`) qui réconcilie l’identité du programme, le dernier événement confirmé matériellement (`ST50`) et la confiance physique par domaine (`XY` vs `Z`), sans jamais réduire la reprise à un simple saut de ligne `.sbp`.

## Inclus

- Journal durable orienté ajout (`NDJSON` séquencé) + lecture tolérante aux coupures brutales (ligne finale tronquée détectée et ignorée proprement sans perte des événements précédents), documenté dans `docs/recovery/RECOVERY_MODEL.md`.
- Identité durable du job (`source_sha256`, `plan_sha256`, `compiler_version`, `profile_id`, `profile_revision`) avec refus strict de reprise automatique si le fichier `.sbp`, le plan compilé ou le profil machine a changé.
- Distinction des 6 classes d’incident (`UiCrashOnly`, `DaemonCrash`, `HostUsbDisconnect`, `ControllerPowerLoss`, `EmergencyStopOrIntervention`, `StockOrToolMoved`) et dégradation déterministe vers `GuidedRecovery` avec liste explicite de vérifications opérateur obligatoires.
- Générateur pur `plan_recovery` produisant un `RecoveryPlan` inspectable (jamais exécuté implicitement) : point de reprise sûr (`Safe` / `Caution` / `Unsafe`), recouvrement configurable (`overlap_mm`), restauration de `ProgramState`, interdiction de rejouer automatiquement les hooks de préparation (`C2`/`C3`/`C9`) ou pauses déjà acquittées.

## Hors périmètre

- L’exécution réelle du `RecoveryPlan` sur le moteur de streaming (`R-010` en `M8`) et son affichage interactif dans l’application Tauri (`R-025` en `M9.3`).
- Toute communication USB réelle avec la machine.

## Dépendances

- `R-022` (`M3.1`), `R-006` (`M5` — `ExecutionPlan` et reconstruction `ProgramState`) et `R-009` (`M7A` — profil & règles d’invalidation).

## Critères d'acceptation

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent sans erreur ni avertissement.
- Les tests couvrent : écriture/relecture durable + tolérance à une ligne tronquée par crash, refus en cas de dérive SHA-256 ou révision de profil, sélection `FastResume` vs `GuidedRecovery` selon les 6 classes d’incident, et non-rejeu des hooks `C2`/`C3`/`C9`.

## Vérifications de l'utilisateur

- Relire `docs/recovery/RECOVERY_MODEL.md` et exécuter `cargo test -p fabsbp-journal` pour valider le modèle de reprise avant `M8`.
