---
id: R-016
titre: "M12.1 — Déplacements manuels et pose manuelle des zéros XY/Z"
resume: "Activer dans l’application bureau macOS le jogging manuel borné, GoToCoordinates, l’arrêt contrôlé immédiat et la pose manuelle séparée de X0, Y0 et Z0."
statut: livree
jalon: M12
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Permettre à l’opérateur de déplacer réellement la ShopBot PRS depuis l’application bureau macOS (`Tauri v2` + `fabsbp-daemon`) pour positionner sa fraise au-dessus de la pièce, envoyer le portique à des coordonnées précises et poser manuellement ses zéros `X0`, `Y0` et `Z0` (cale/feuille) avec la même confiance physique que sous SB3, sans exposer encore de palpage motorisé ni d’exécution de programme.

## Inclus

- Déverrouillage explicite de l’autorité `LEVEL 5 — MANUAL MOTION` dans le démon relié au contrôleur V2xx réel (`nusb`, anti-veille macOS actif).
- Jogging manuel pas-à-pas (incréments `0,1 / 1 / 10 / 50 mm`) et continu borné par les plafonds de vitesse du `MachineProfile` et **bloqué par les butées logicielles (*soft limits*)** dans l’enveloppe physique (`[0, 600] × [0, 1200] mm` dès que XY est référencé, et sur Z dès que la borne Z est connue), avec arrêt contrôlé immédiat (rampe `0x78` propre) dès le relâchement, l’approche d’une limite, la perte de focus (`window.blur`) ou `Stop`.
- Déplacement ciblé réel via `GoToCoordinates` (repère Travail ou Machine, option remontée `SafeZ` d’abord, **refus avant départ si la cible sort des limites machine**, validation explicite avant départ).
- Pose manuelle séparée de `X0`, `Y0` et `Z0` (écriture `0x81` / décalage travail + mise à jour traçable de `MachineState` et `JobSetupState`), avec choix explicite `Dessus du brut` (`StockTop`) vs `Plateau / martyr` (`Spoilboard`) lors de la pose `Z0`.
- Interdiction absolue d’émettre un zéro automatique au chargement d’un `.sbp`, et neutralisation de toute commande de broche ou de sortie (`OUT == 0x00`).

## Hors périmètre

- Le référencement machine motorisé sur fins de course XY et le palpage Z motorisé sur platine `IN1` (isolés dans `R-026` / `M12.2`).
- L’exécution automatique d’un fichier `.sbp` (`R-017` / `M13`) et le pilotage broche/aspiration (`R-019` / `M15`).

## Dépendances

- `R-015` (`M11` mouvements contraints validés sur X, Y et Z), `R-024` (`M9.2`) et `R-012` (`M9A`).

## Critères d'acceptation

- Chaque mouvement manuel (`jog` incrémental, `jog` continu, `GoToCoordinates`) respecte les plafonds du profil, s’arrête immédiatement sur relâchement / `window.blur` / `Stop` et renvoie une position `ST50` exacte (`±0 pas`).
- Poser `X0` n’altère ni `Y0` ni `Z0` ; poser `Z0` exige un choix visible `StockTop`/`Spoilboard` et met à jour uniquement la confiance Z dans `MachineState`.
- Charger un fichier `.sbp` ne déclenche aucun mouvement ni aucune modification des origines ; `OUT` reste strictement `0x00`.
- Retour nominal vérifié sous Windows SB3 en fin de séance.

## Vérifications de l'utilisateur

- Tester à l’atelier depuis l’app bureau macOS (broche `OFF`, sans fraise) le jog sur X/Y/Z, l’arrêt sur perte de focus, un `GoToCoordinates` avec `SafeZ` et la pose séparée de `X0`, `Y0` et `Z0` (brut vs martyr), puis confirmer le retour nominal SB3.
