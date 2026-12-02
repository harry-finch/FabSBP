---
id: R-012
titre: "M9A — Préparation guidée et séquences avant et après tâche"
resume: "Exécuter pas à pas sur faux matériel les séquences structurées de préparation avant tâche et de dégagement/stationnement après tâche issues du profil."
statut: livree
jalon: M9A
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Supprimer les oublis coûteux avant et après usinage (oubli de la platine Z, mauvais Z0 brut vs martyr, fraise non vérifiée, bridage ou aspiration oubliés, dégagement final incomplet) en guidant l’opérateur dans une checklist active et visuelle dont chaque étape s’appuie sur la vraie confiance machine (`MachineState`) plutôt que sur des cases cochées aveuglément.

## Inclus

- Modèle et exécution sur faux matériel des séquences structurées **avant tâche** (référencement XY si requis, origine travail XY, référence Z + choix `Dessus du brut` / `Plateau / martyr`, allumage aspiration `StartDustExtraction`, vérification outil/bridage, confirmations opérateur), **changement d’outil** (`tool_change_position_mm` + `tool_change_actions` : arrêt broche → dégagement Z → déplacement vers la zone d’accès clés → confirmation opérateur → double palpage Z sans toucher `X0/Y0`) et **après tâche** (arrêt broche, remontée `SafeZ` ou dégagement vers le futur fin de course Z haut lorsque `z_has_switch = true`, stationnement parcage, arrêt aspiration).
- Option de dégagement post-palpage Z (`post_probe_retract` : `SafeZ` par défaut, ou montée jusqu’au fin de course Z haut `TopLimitSwitch` uniquement quand `z_has_switch = true` dans le profil).
- Parcours pas-à-pas dans le poste de conduite accompagné de schémas explicites (`fab-technical-diagram` : origine XY, Z dessus brut vs martyr, pose et retrait de la platine Z `3,2 mm`).
- Couplage strict à `MachineState` : une étape « Z0 prêt » ou « XY référencé » ne peut jamais être validée tant que le démon ne confirme pas la confiance correspondante ; un changement d’outil invalide automatiquement l’étape Z0 seule sans effacer l’origine XY.
- Éditeur visuel simple pour activer/réordonner les étapes structurées autorisées dans le profil (avec niveau d’autorité requis affiché sur chaque étape) et journalisation de chaque transition dans `fabsbp-journal`.

## Hors périmètre

- **Les scripts OpenSBP personnalisés arbitraires** restent désactivés et inexécutables (seules les actions structurées typées sont autorisées).
- Aucune exécution sur machine réelle ni commande de sortie physique en `M9A` (tout tourne sur `FakeV2xxController` ; le réel commence en `M12`–`M15`).

## Dépendances

- `R-011` (`M9.1`), `R-024` (`M9.2`), `R-025` (`M9.3`), `R-009` (`M7A`) et `R-010` (`M8`).

## Critères d'acceptation

- Il est impossible de démarrer une tâche simulée tant qu’une étape obligatoire de la séquence avant tâche reste insatisfaite ou en discordance (ex. Z0 sur `StockTop` pour un fichier `tr9.sbp` déclaré `Spoilboard`).
- Simuler un changement d’outil invalide immédiatement l’étape de référence Z dans le parcours guidé tout en préservant la confiance XY.
- Chaque étape accomplie ou invalidée apparaît dans le journal d’exécution avec son horodatage, et la séquence après tâche exécute dans l’ordre dégagement Z puis parcage simulé.
- `npm run check`, `npm run build` et `cargo test --workspace` passent sans erreur.

## Vérifications de l'utilisateur

- Dérouler un cycle complet de préparation avant tâche et de fin de tâche sur faux matériel (y compris une discordance Z0 brut/martyr et un changement d’outil simulé) et vérifier que le parcours est fluide et rassurant pour l’atelier.
