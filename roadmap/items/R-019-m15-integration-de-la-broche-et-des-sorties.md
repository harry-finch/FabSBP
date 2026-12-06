---
id: R-019
titre: "M15 — Intégration de la broche et des sorties"
resume: "Activer sous supervision le pilotage natif de l’électrobroche HSD (OUT1/OUT4 sur COM6 + vitesse RPM Modbus RTU sur COM7) et la commande d’aspiration si câblée."
statut: specifiee
jalon: M15
cree: 2026-11-29
maj: 2026-12-06
livree:
---
## But

Donner à FabSBP la maîtrise complète et sûre de l’électrobroche HSD `AT/MT 1073-070` (`18 000 tr/min`) — à la fois la marche/arrêt (`OUT1`/`OUT4` sur `COM6`) et le réglage réel vérifié de la vitesse de rotation (`Modbus RTU` sur `COM7`, que SB3 ne pilotait pas correctement avant notre diagnostic `M2`) — ainsi que la commande d’aspiration des copeaux sur sortie auxiliaire (`OUT5`–`OUT12`) lorsqu’elle est câblée, le tout avant la première coupe dans la matière.

## Inclus

- Déverrouillage explicite de l’autorité `LEVEL 7 — SPINDLE & OUTPUTS` avec procédure supervisée dédiée (`docs/protocol/TEST_PROTOCOL_M15.md`, **sans fraise**, pince/écrou serré ou broche dégagée, arrêt d’urgence sous la main).
- **Pilotage broche natif obligatoire (`COM6` + `COM7`)** :
  - Avant tout démarrage `OUT1` : envoi de la consigne RPM sur `COM7` (`FC 0x10`, reg `0x0280`, bornée à la plage sûre de la broche HSD du profil), **relecture de confirmation (`FC 0x03`, reg `0x0023`)**, et **refus de démarrer** si `COM7` ne répond pas ou si la vitesse relue diverge.
  - Démarrage broche via `0xF0` (`OUT1` + `OUT4`, miroir vérifié dans `ST50[49]`) avec temporisation de montée en régime (`spindle_warmup_s`) avant tout mouvement d’usinage.
  - **Télémétrie Modbus VFD en lecture seule (`COM7`) — démarrage effectif, courant/charge moteur et défauts** :
    - Vérifier en lecture seule les registres d’état du variateur VFD (`RUN` / fréquence ou vitesse réelle de sortie, **courant de sortie en ampères / pourcentage de charge moteur**, et registre de défaut/alarme VFD).
    - Si l’état `RUN` / fréquence réelle est disponible : bloquer automatiquement l’avance avant tout mouvement si la broche reste à `0 Hz` après `C6` (clé de sécurité broche oubliée sur `OFF` ou défaut variateur), et basculer le rappel de clé broche de la modale de départ sur `ON` pour les modes broche active.
    - Si le **courant / la charge moteur** est disponible : relever la ligne de base à vide (`10 000` et `12 000 tr/min`), exposer la mesure dans la télémétrie et le journal (comme donnée mesurée distincte de la consigne), afin de préparer une détection calibrée de surcharge, bourrage ou casse d’outil sur les coupes réelles (`M16+`, en mode observation/alerte d’abord).
  - Changement de vitesse supervisé (`10 000` → `12 000 tr/min`), arrêt propre (`0xF0 00 00`), et coupure automatique garantie sur `Pause`, `Abort`, `IN4` Stop, perte USB ou fermeture du démon.
  - **Commande manuelle Marche / Arrêt broche dans l’interface (`TrustStrip`)** : déverrouillage en `LEVEL 7` du bouton **Broche** placé à côté d’**Aspiration** (allumage uniquement après modale de confirmation — zone dégagée, EPI, arrêt d’urgence et clé broche armée — et coupure immédiate sans modale).
- **Commande manuelle et séquencée d’aspiration (`OUT5`–`OUT12`) — qualification séparée et optionnelle** :
  - Si le relais/contacteur d’aspiration est câblé sur l’armoire : qualification dédiée ON/OFF + intégration dans les séquences avant/après tâche (`M9A`).
  - Si le câblage aspiration n’est pas encore installé à l’atelier : la sortie reste marquée `non qualifiée / désactivée` dans le profil sans bloquer la validation de la broche ni le passage à `M16`.

## Hors périmètre

- Tout enlèvement de matière ou coupe dans un matériau (`R-020` / `M16`).
- L’activation automatique d’une sortie non qualifiée par simple modification du fichier profil (une ligne TOML ne vaut jamais autorité matérielle).

## Dépendances

- `R-017` (`M13` exécution en l’air validée), `R-018` (`M14` reprise validée) et preuves filaires `M2` (`06` + `08-spindle.pcapng`).

## Critères d'acceptation

- En l’absence de réponse valide sur `COM7` (ou si la consigne demandée sort de la plage du profil), FabSBP refuse d’activer `OUT1` et affiche la cause exacte.
- Sur machine réelle (sans fraise) : `10 000 tr/min` puis `12 000 tr/min` commandés depuis l’app bureau macOS se confirment à la fois en relecture Modbus `0x0023`, sur l’afficheur du variateur et à l’oreille ; `ST50[49]` reflète exactement `OUT1`/`OUT4`.
- La capacité du variateur `COM7` à exposer les registres d’état `RUN` / fréquence réelle, de **courant / charge moteur** et de défaut VFD est tranchée factuellement (`CONFIRMED` avec adresses/échelles exactes ou `NON_SUPPORTÉ`) ; si supportée, la garde « broche à `0 Hz` / clé `OFF` » bloque l’avance après `C6` et la charge à vide est affichée et journalisée.
- Appuyer sur `Pause`, `Stop` ou simuler un défaut coupe immédiatement `OUT1`/`OUT4` (`ST50[49] == 0x00`) ; un essai en l’air complet avec broche active respecte la séquence montée en régime → parcours → arrêt broche.
- Si l’aspiration est câblée, sa commande ON/OFF est vérifiée indépendamment ; sinon son état non qualifié est clairement affiché sans bloquer `M16`.

## Vérifications de l'utilisateur

- Exécuter à l’atelier `docs/protocol/TEST_PROTOCOL_M15.md` (sans fraise, zone dégagée) : vérifier l’allumage/arrêt broche, le changement réel de vitesse (`10 000` / `12 000 tr/min`) sur le variateur, la coupure immédiate sur `Pause`/`Stop`, et l’aspiration si câblée.
