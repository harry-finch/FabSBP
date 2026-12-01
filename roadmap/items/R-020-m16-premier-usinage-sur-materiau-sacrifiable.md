---
id: R-020
titre: "M16 — Premier usinage sur matériau sacrifiable"
resume: "Réaliser depuis macOS la première coupe supervisée dans du MDF ou contreplaqué de chute (carré 40 × 40 mm + cercle/poche 2–3 mm) avec contrôle dimensionnel et pause/reprise maîtrisée."
statut: specifiee
jalon: M16
cree: 2026-11-29
maj: 2026-12-01
livree:
---
## But

Valider en conditions réelles d’enlèvement de matière la chaîne complète FabSBP sur macOS — préparation guidée, référencement XY, palpage Z sur le brut, broche à la bonne vitesse RPM, trajectoire linéaire et circulaire (`CG`), pause/reprise en cours de coupe et fin de tâche propre — sur une chute de MDF ou contreplaqué sans enjeu avant la campagne atelier finale.

## Inclus

- Déverrouillage explicite de l’autorité `LEVEL 8 — SUPERVISED CUTTING` avec protocole dédié (`docs/protocol/TEST_PROTOCOL_M16.md`).
- Fichier `.sbp` témoin de coupe simple et conservateur sur **chute de MDF ou contreplaqué** :
  - Géométrie : **carré extérieur ou rainure `40 × 40 mm` + cercle/poche circulaire (arc `CG`)**, profondeur prudente **`2 à 3 mm`**, avances et vitesse broche conservatrices adaptées à la fraise montée.
  - Exécution complète depuis l’application bureau macOS : référencement XY (`M12.2`), X0/Y0 sur la chute, double palpage Z (`StockTop`), vérification prévol (outil, bridage, aspiration manuelle ou asservie), usinage complet avec suivi progression/ETA live.
  - **Une pause volontaire maîtrisée** en cours de coupe (remontée `SafeZ` + arrêt broche vérifiés), inspection visuelle de la fraise/coupe, puis **reprise propre** (redémarrage broche + montée en régime + redescente exacte + fin de pièce) sans marque d’écart notable.
- Contrôle métrologique post-coupe au pied à coulisse : dimensions `X`, `Y`, diamètre du cercle et profondeur `Z`, comparaison durée prévue (`M7`) vs durée réelle, et promotion documentée des derniers champs mesurés dans `MachineProfile`.

## Hors périmètre

- Aucune panne provoquée volontairement (pas de débranchement USB ni de coupure secteur pendant la coupe ; les pannes ont déjà été qualifiées en `M14`).
- Usinages longs multi-outils ou pièces de production (réservés à `M17` / `R-021`).

## Dépendances

- `R-019` (`M15` broche et sorties validées), `R-018` (`M14`), `R-017` (`M13`) et `R-026` (`M12.2`).

## Critères d'acceptation

- La coupe témoin dans le MDF/contreplaqué se déroule sans vibration anormale, décrochage, perte de pas ni alarme intempestive ; la broche tourne à la vitesse exacte commandée.
- Les cotes mesurées au pied à coulisse (`40 × 40 mm`, diamètre du cercle, profondeur `2–3 mm`) sont conformes à la tolérance mécanique habituelle de la ShopBot PRS (`<= ±0,3 mm`).
- La pause et la reprise en cours de coupe s’enchaînent proprement (arrêt broche, dégagement `SafeZ`, redémarrage broche avec temporisation avant plongée) sans décalage visible de trajectoire.
- Le journal durable et le bilan d’écart durée prévue vs durée réelle sont archivés.

## Vérifications de l'utilisateur

- Exécuter la première coupe témoin dans une chute de MDF/contreplaqué selon `docs/protocol/TEST_PROTOCOL_M16.md`, mesurer les cotes au pied à coulisse, évaluer la qualité de la pause/reprise et de l’état de surface, puis valider `M16`.
