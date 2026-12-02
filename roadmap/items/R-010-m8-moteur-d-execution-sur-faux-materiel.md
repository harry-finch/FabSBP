---
id: R-010
titre: "M8 — Moteur d’exécution et harnais CLI sur faux matériel"
resume: "Tester le cycle complet d’exécution et le harnais CLI supervisé sur le contrôleur simulé en consommant les contrats de profil, journal et chronologie."
statut: livree
jalon: M8
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Avant toute écriture réelle sur la machine, l’opérateur et le projet ont besoin d’un moteur d’exécution déterministe qui assemble enfin le compilateur `.sbp`, le profil machine, le journal durable, la chronologie et le contrôleur V2xx simulé. Ce jalon permet d’éprouver l’ensemble du cycle de vie d’une tâche (prévol, diffusion par blocs, pause confirmée, intervention manuelle, surcharge d’avance, reprise et pannes injectées) entièrement hors ligne via un harnais CLI inspectable.

## Inclus

- Machine à états complète d’exécution dans le démon (`fabsbp-daemon`) consommant `ExecutionPlan` (`R-006`), `MachineProfile` / `JobSetupState` (`R-009`), `AppendJournal` / `plan_recovery` (`R-007`), `JobTimeline` / `RuntimeEtaSnapshot` (`R-008`) et `FakeV2xxController` + `FakeSpindleModbus` (`R-004`).
- Prévol strict avant démarrage : blocage automatique si profil invalide, si une origine requise (XY ou Z) n’est pas fiable, si le type de surface Z (`StockTop` vs `Spoilboard`) diverge de celui déclaré dans le `.sbp`, ou si **l’enveloppe du dessin translatée par l’origine travail active (`work_origin_machine + bounds_mm`) sort du plateau machine (`[0, 600] × [0, 1200] mm` en XY, ou dépasse la course Z / profondeur martyr autorisée)** — en affichant l’axe et le dépassement exact en mm.
- Butées logicielles permanentes (*soft limits*) côté moteur : tout déplacement manuel, `GoToCoordinates` ou segment de plan dont la cible en coordonnées machine sort de l’enveloppe est **refusé ou stoppé avant la limite** dès que l’axe est référencé (avec avertissement explicite si un axe n’est pas encore référencé).
- Générateur de flux de pas V2xx (`192 B` / `1024 B`, sommes de contrôle `SUM mod 256`, gestion du tampon 8 emplacements) distinguant explicitement `ControllerBuffered` (`ACK6`) et `ExecutionConfirmed` (`ST50`), avec modulation d’avance live (override coupe uniquement).
- Cycle complet de pause confirmée (`Hold`), intervention manuelle simulée (avec verrouillage de ré-entrée si jog en pause), reprise sûre, arrêt contrôlé (`Abort`) et gestion de fin de tâche.
- Harnais CLI supervisé (`fabsbp run-sim` / sous-commandes d’inspection) capable de rejouer un `.sbp` réel de l’atelier sur le faux contrôleur, d’injecter des pannes (déconnexion USB, entrée `IN4` Stop, checksum corrompu, coupure brutale du processus) et de démontrer la reprise à partir du journal durable.

## Hors périmètre

- Toute communication USB réelle avec la machine (autorité strictement bornée à `LEVEL 0 — OFFLINE ONLY` dans `M8` ; les essais réels commencent en `M10`/`M11`).
- L’interface graphique Tauri/Svelte (`R-011`, `R-024`, `R-025`, `R-012`).
- Les cycles de référencement XY et palpage Z sur machine réelle (`R-026`).

## Dépendances

- `R-004` (`M3.2`), `R-006` (`M5`), `R-009` (`M7A`), `R-027` (`M7B`) déjà livrés.
- Validation de `R-007` (`M6`, `A-015`) et `R-008` (`M7`, `A-016`).
- Passage de la porte de viabilité `R-023` (`M4.2`) après l’essai atelier `R-005` (`M4.1`).

## Critères d'acceptation

- Un `.sbp` réel de l’atelier (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`) refuse de démarrer tant que le prévol (`MachineState` + `JobSetupState`) n’est pas satisfait, en indiquant la raison exacte.
- En exécution nominale sur `FakeV2xxController`, tous les blocs générés passent `verify_motion_block` et `decode_step_stream`, la position finale `ST50` correspond au plan compilé, et le journal durable enregistre chaque jalon.
- L’injection d’une pause suivie d’un jog manuel verrouille toute reprise directe et impose une séquence de ré-entrée ; l’injection d’une déconnexion USB ou d’un déclenchement `IN4` bascule immédiatement le moteur en défaut et produit un plan de reprise guidée exploitable après redémarrage du démon.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent sans erreur ni avertissement.

## Vérifications de l'utilisateur

- Exécuter le harnais CLI simulé sur un fichier `.sbp` réel de l’atelier (exécution nominale, pause/reprise et scénario de panne injectée) et vérifier la clarté des états et du journal généré.
