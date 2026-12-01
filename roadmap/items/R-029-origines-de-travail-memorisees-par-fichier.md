---
id: R-029
titre: "Origines de travail mémorisées par fichier / gabarit (restaurables après référencement absolu)"
resume: "Mémoriser le décalage d’origine travail en coordonnées machine absolues (par fichier .sbp ou repère nommé) afin de le restaurer explicitement après un référencement machine, avec prise en charge future d’un fin de course Z."
statut: idee
jalon: M12
cree: 2026-12-01
maj: 2026-12-01
livree:
---


## Pistes et garde-fous CNC

- **Mémorisation en coordonnées machine absolues** : à chaque pose de `X0/Y0` alors que XY est référencé (`homed_axes.x && homed_axes.y`, répétabilité mesurée `0,04 mm` sur `IN2`/`IN3`), mémoriser le décalage `work_origin_xy_machine_mm` associé au fichier `.sbp` (et optionnellement enregistrable comme gabarit/butée nommée réutilisable entre fichiers) ainsi que le mode de surface Z (`StockTop` vs `Spoilboard`).
- **Restauration explicite (jamais silencieuse)** : après un référencement machine absolu (`C3`), proposer explicitement à l’opérateur de restaurer l’origine travail XY mémorisée, avec action optionnelle « Aller vérifier au-dessus du `(0, 0)` en `SafeZ` ». Synergie directe avec la reprise après coupure secteur (`M6`/`M14`).
- **Règle Z actuelle et futur fin de course Z (`z_has_switch`)** :
  - Tant que `z_has_switch = false` dans `MachineProfile`, seul XY est restaurable après `C3` ; `Z0` reste systématiquement à refaire (palpage platine `3,2 mm` ou cale manuelle).
  - Lorsque l’opérateur ajoutera un capteur de fin de course haut sur Z (`z_has_switch = true`, déjà prévu dans `fabsbp-profile`), FabSBP pourra aussi prendre en charge le référencement absolu Z (enveloppe haute + `SafeZ` fiable) — tout en continuant d’invalider `Z0` sur changement d’outil (la longueur de sortie de fraise changeant entre outils) et en exigeant une confirmation explicite « même fraise non démontée » avant toute restauration d’un décalage Z.

Idée proposée par l’utilisateur le 1er décembre 2026 ; à spécifier après `M12.2`.
