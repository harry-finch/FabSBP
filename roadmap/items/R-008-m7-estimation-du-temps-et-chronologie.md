---
id: R-008
titre: "M7 — Estimation du temps et chronologie"
resume: "Calculer la progression à partir du plan d’exécution, la durée prévue, le temps restant et la chronologie exploitable par l’interface."
statut: livree
jalon: M7
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Fournir un modèle déterministe de durée prévue, de progression issue du plan compilé (jamais du nombre de lignes `.sbp`), d’ETA dynamique (intégrant pauses et surcharge d’avance) et de chronologie par événement exploitable à la fois par la CLI (`fabsbp sbp inspect`) et par la future interface `M9`.

## Inclus

- Module `crates/fabsbp-sbp/src/timing.rs` calculant un `JobTimeline` complet depuis un `ExecutionPlan` : longueur de coupe vs rapide, longueur d’arc circulaire exacte, plafonds Z en plongée, pauses temporisées (`PAUSE N`), temps de montée broche et surcoût d’accélération explicite (`TimingAssumptions`).
- Calculateur `compute_runtime_eta` séparant strictement la durée prévue d’origine (`planned_total_s`) de l’ETA ajustée en cours d’exécution (`remaining_adjusted_s`), tenant compte de `feed_override_pct` (uniquement sur les coupes, jamais sur les rapides/pauses), du temps en pause (`paused_s`) et d’un facteur de calibration empirique borné.
- Affichage du résumé durée/distances dans `fabsbp sbp inspect` et tests unitaires déterministes incluant les 3 fichiers VCarve réels de l’atelier.

## Hors périmètre

- La commande de vitesse ou de trajectoire machine (l’ETA reste strictement informatif et ne modifie jamais la cinématique).
- L’intégration graphique dans l’application Tauri (`R-025` en `M9.3`).

## Dépendances

- `R-006` (`M5` — `ExecutionPlan`) livré.

## Critères d'acceptation

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent sans erreur ni avertissement.
- La progression vient du plan compilé (cumul de durée/distance) et non du nombre de lignes source ; `feed_override_pct = 50 %` double la durée restante des segments de coupe sans altérer `planned_total_s`.
- `fabsbp sbp inspect` affiche une estimation cohérente sur `contour-1.sbp`, `tr9.sbp` et `trophee.sbp`.

## Vérifications de l'utilisateur

- Exécuter `cargo run -p fabsbp-cli -- sbp inspect tests/fixtures/sbp/atelier/tr9.sbp` (et `contour-1.sbp`, `trophee.sbp`) et vérifier que les durées estimées et distances coupe/rapide sont réalistes pour l’atelier.
