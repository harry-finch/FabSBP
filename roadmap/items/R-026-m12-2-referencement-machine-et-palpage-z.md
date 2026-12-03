---
id: R-026
titre: "M12.2 — Référencement machine et palpage Z motorisé"
resume: "Qualifier séparément les fins de course XY (IN2/IN3) et la platine Z (IN1), puis implémenter le référencement XY double passe et le double palpage Z supervisés."
statut: livree
jalon: M12
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Rendre le référencement machine XY et le palpage Z sur platine `3,2 mm` aussi fiables et répétables que sous SB3 (tout en évitant tout crash d’outil par oubli de pince crocodile ou faux contact capteur), en s’appuyant sur l’arrêt matériel natif sur entrée (`0x40`) prouvé en `M2`.

## Inclus

- Qualification individuelle préalable de chaque capteur en direct avant mouvement : `IN1` (platine Z `3,2 mm`, actif bas `0x10 -> 0x00`), `IN2` (prox X NC, `0x00 -> 0x20`) et `IN3` (prox Y NC, `0x00 -> 0x40`), avec refus immédiat de démarrer si un capteur est déjà actif à l’état initial.
- **Cycle de référencement machine XY (`C3` natif)** fidèle au comportement observé en `M2` (`07-xy0.pcapng`) :
  - Approche `-X` armée matériellement sur `IN2` → écriture décalage capteur `X` → recul `+25,4 mm` → approche lente de confirmation → mise à `0,00 mm`.
  - Approche `-Y` armée matériellement sur `IN3` → écriture décalage capteur `Y` → recul `+25,4 mm` → approche lente de confirmation → mise à `0,00 mm`.
  - Remontée `SafeZ` préalable si configurée ; mise à jour explicite de la confiance `homed_axes` (X et Y uniquement, jamais Z).
- **Cycle de double palpage Z motorisé (`C2` natif)** sur platine `3,2 mm` :
  - Pré-test tactile **optionnel** de continuité avant descente (l’opérateur peut toucher la platine à la fraise pour confirmer `IN1` avant que Z ne descende).
  - Descente lente armée matériellement sur `IN1` (blocs `128 B`, course maximale bornée), recul court, **seconde touche lente de vérification** avec **contrôle automatique de répétabilité (`écart < 0,2 mm`)** : refus et alerte claire si l’écart dépasse `0,2 mm` ou si la course max est atteinte sans contact.
  - Écriture `0x81` tenant compte de l’épaisseur de platine (`3,2 mm` du profil), dégagement `SafeZ`, enregistrement explicite de la surface choisie (`StockTop` vs `Spoilboard`) et rappel visuel de retirer la platine.

## Hors périmètre

- Tout référencement sur fin de course Z (absent sur cette ShopBot PRS).
- L’exécution automatique d’un fichier `.sbp` complet (`R-017` / `M13`) et toute activation de sortie/broche (`OUT == 0x00`).

## Dépendances

- `R-005` (`M4.1`), `R-009` (`M7A` profil), `R-016` (`M12.1`) et preuves filaires `M2` (`02` et `07`).

## Critères d'acceptation

- Lancer un référencement XY alors que `IN2` ou `IN3` est déjà déclenché, ou un palpage Z alors que `IN1` est déjà en contact, est refusé avant tout mouvement avec un message clair.
- Sur machine réelle : le référencement XY atteint une répétabilité `<= 0,1 mm` entre passe rapide et passe lente et met à jour `homed_axes = (X=true, Y=true, Z=false)`.
- Sur machine réelle : le double palpage Z s’arrête instantanément au contact de la platine `3,2 mm`, rejette tout écart `>= 0,2 mm` entre les deux touches, positionne Z exactement à la hauteur attendue et met à jour la confiance Z sans effacer l’origine XY.
- Protocole d’essai dédié `docs/protocol/TEST_PROTOCOL_M12_2.md` rédigé et respecté.

## Vérifications de l'utilisateur

- Tester à l’atelier (broche `OFF`) le pré-test capteurs `IN1`/`IN2`/`IN3`, un cycle complet de référencement XY et un double palpage Z (en vérifiant la hauteur au-dessus du martyr/brut à la cale), avec retour nominal SB3 vérifié.
