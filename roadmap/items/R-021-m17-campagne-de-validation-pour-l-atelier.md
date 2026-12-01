---
id: R-021
titre: "M17 — Campagne de validation pour l’atelier"
resume: "Exécuter la campagne représentative de qualification sur le Mac d’atelier (vrais .sbp VCarve, tâches longues, multi-outils, reprises, sauvegardes) et documenter les risques résiduels."
statut: specifiee
jalon: M17
cree: 2026-11-29
maj: 2026-12-01
livree:
---
## But

Amener FabSBP au niveau « prêt pour l’usage quotidien supervisé à l’atelier » sur le **Mac principal (macOS natif `nusb`)** tout en gardant le PC Windows SB3 comme secours jusqu’au feu vert final : valider des tâches réelles représentatives (fichiers VCarve de l’atelier, durées plus longues, changements d’outil, reprises, cas d’erreur), lever ou documenter chaque risque résiduel, et promouvoir le `MachineProfile` atelier en `PhysicalValidated`.

## Inclus

- Plan de campagne et rapport de validation `docs/VALIDATION.md` structurant l’ensemble des essais sur le Mac d’atelier :
  1. **Fichiers `.sbp` réels issus de VCarve** (type `contour-1.sbp`, `tr9.sbp` en `Spoilboard`, `trophee.sbp` en `StockTop`), incluant une tâche plus longue (`>= 15 min`) pour vérifier la stabilité USB, thermique/anti-veille et la calibration ETA (`M7`).
  2. **Enchaînement multi-outils / changement d’outil** : vérification de l’invalidation Z0 seule (XY conservé), nouveau double palpage Z (`3,2 mm`) et enchaînement sans dérive.
  3. **Robustesse aux erreurs opérateur et fichiers** : `.sbp` malformé, commande non prise en charge (`GOTO`), discordance `StockTop`/`Spoilboard`, dépassement `600 × 1200 mm`, déclenchement entrée `IN4` Stop, perte d’alimentation simulée hors coupe et rétention/nettoyage des journaux durables.
  4. **Cycle de vie des profils** : export/sauvegarde et restauration du `MachineProfile` atelier, résolution des 4 derniers `placeholder` restants et passage explicite en `PhysicalValidated`.
- Liste formelle des **limites connues et risques résiduels** (notamment maintien d’une supervision humaine permanente, absence de fin de course Z matériel, compatibilité Windows WinUSB reportée hors v1 si non requise).

## Hors périmètre

- Portage et qualification Windows (`WinUSB` / Zadig) — reportés après v1, le poste quotidien validé étant le **Mac d’atelier** (`nusb` natif) et le PC Windows SB3 restant intact en secours.
- Usinage sans surveillance humaine (interdit en atelier CNC).

## Dépendances

- `R-020` (`M16` premier usinage validé) et ensemble des jalons `M0`–`M16`.

## Critères d'acceptation

- Tous les cas de la campagne `docs/VALIDATION.md` (fichiers VCarve réels en `StockTop` et `Spoilboard`, tâche longue `>= 15 min`, changement d’outil, refus de fichiers malformés, sauvegarde/restauration de profil) sont exécutés et documentés avec statut `PASS` ou déviation explicitement acceptée.
- Le profil `profiles/shopbot-prs-atelier.toml` ne contient plus aucun champ `placeholder` non justifié et atteint le statut `PhysicalValidated` avec traçabilité des mesures réelles.
- Les risques résiduels et consignes d’exploitation quotidienne sur macOS (incluant la procédure de bascule secours vers Windows SB3) sont consignés dans `docs/VALIDATION.md` et `README.md`.

## Vérifications de l'utilisateur

- Conduire la campagne atelier `docs/VALIDATION.md` sur le Mac devant la ShopBot PRS, relire le bilan des risques résiduels et prononcer le feu vert d’usage quotidien atelier (clôture de la feuille de route v1).
