---
id: R-029
titre: "Origines de travail mémorisées par fichier / gabarit (restaurables après référencement absolu)"
resume: "Mémoriser le décalage d’origine travail en coordonnées machine absolues (par fichier .sbp ou repère nommé) afin de le restaurer explicitement après un référencement machine, avec prise en charge future d’un fin de course Z."
statut: a-tester
jalon: M12
cree: 2026-12-01
maj: 2026-12-06
livree:
---

## But

Permettre à l’opérateur de mémoriser ses origines de travail XY (butée fixe, gabarit récurrent ou fichier `.sbp` en cours) en **coordonnées machine absolues** après un référencement `XY` (`IN2`/`IN3`), puis de les restaurer explicitement après un redémarrage ou une coupure sans jamais restaurer silencieusement ni invalider les garanties de `Z0`.

## Inclus

- Stockage durable côté démon (`crates/fabsbp-daemon/src/work_origins.rs`, fichier JSON atomique `~/.fabsbp/work-origins.json`) des repères `WorkOriginPreset` (`id`, `name`, `source_file` optionnel, `machine_x_mm`, `machine_y_mm`, `preferred_z_surface` indicatif, horodatage, note).
- Commandes IPC dédiées : `save_work_origin_preset`, `apply_work_origin_preset`, `delete_work_origin_preset`, avec exposition temps réel `work_origin_presets` dans `DaemonSnapshot`.
- **Garde-fous CNC stricts côté démon** :
  - L’enregistrement exige **`XY` référencé (`Trusted`)** et **`X0`/`Y0` établis (`Trusted`)** dans l’enveloppe du profil actif.
  - La restauration est **toujours explicite** (jamais automatique au chargement d’un `.sbp`), **refusée si `XY` n’est pas référencé** ou pendant un job actif/en pause, et bornée à l’enveloppe du profil actif.
  - Tant que `z_has_switch = false`, la restauration applique **strictement `X0`/`Y0`** et **ne touche jamais `Z0`** (qui reste à poser par palpage platine `3,2 mm` ou cale manuelle).
- Encart compact **Repères XY mémorisés** dans [ManualZeroPanel.svelte](../../ui/src/components/ManualZeroPanel.svelte) avec mémorisation, mise en évidence du repère correspondant au `.sbp` chargé, restauration explicite, bouton optionnel *« Vérifier (0, 0) en SafeZ »*, et suppression.

## Hors périmètre

- Restauration automatique ou silencieuse d’une origine au chargement d’un fichier `.sbp`.
- Restauration d’un décalage `Z0` avant installation et qualification d’un capteur de fin de course Z haut (`z_has_switch = true`) + confirmation « même fraise non démontée ».

## Dépendances

- `R-026` (`M12.2` référencement XY `IN2`/`IN3`, répétabilité mesurée `0,04 mm`).

## Critères d'acceptation

- Enregistrer ou restaurer un repère XY sans `XY` référencé est refusé côté démon avec un message explicite.
- Les repères persistent sur disque après redémarrage complet du démon.
- Restaurer un repère rétablit exactement `(machine_x_mm, machine_y_mm)` comme `X0`/`Y0` sans modifier ni valider `Z0`.
- Les tests d’intégration Rust (`r029_work_origin_presets`) et les tests cockpit Svelte (`ui/tests/cockpit.test.mjs`) passent à 100 %.

## Vérifications de l'utilisateur

Tester le parcours en simulation (puis optionnellement en `LEVEL 5` après référencement XY) via l’action [A-034](../actions/A-034-tester-les-origines-de-travail-memorisees-r-029.md).
