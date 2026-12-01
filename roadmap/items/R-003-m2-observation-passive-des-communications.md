---
id: R-003
titre: "M2 — Observation passive des communications"
resume: "Observer les échanges entre SB3 et le contrôleur ; SB3 reste l’émetteur et l’utilisateur commande la machine."
statut: livree
jalon: M2
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Observer sur preuves réelles le dialogue entre SB3 et le contrôleur V2xx en capturant passivement leurs échanges USB/série sur le PC Windows pendant que l’utilisateur commande normalement la machine depuis SB3. Ces traces permettent d’établir le format de trame, la gestion du tampon, la sémantique d’acquittement et le comportement de pause sans que FabSBP n’intervienne comme émetteur.

## Inclus

- Procédure de capture passive et réversible sur le PC Windows dédié (ex. `USBPcap` + `Wireshark`), rédigée dans `docs/protocol/CAPTURE_PROTOCOL.md` avec consignes de sécurité et de remise en état.
- Grille graduée de captures supervisées pilotées exclusivement via SB3 : (1) ouverture/repos et trames de maintien, (2) lecture d’entrées/statuts à l’arrêt, (3) courts déplacements manuels en l’air axe par axe, (4) exécution en l’air d’un petit fichier `.sbp` témoin, (5) pause (`Hold`), reprise, abandon et variation d’avance si prise en charge par SB3.
- Spécification empirique du protocole observé dans `docs/protocol/V2XX_WIRE_FORMAT.md` : type de transferts USB/FTDI, cadrage et délimiteurs, séquences/sommes de contrôle, régulation de flux, structure des retours d’état et de position.
- Analyse dédiée de la question clé de reprise : ce que le contrôleur renvoie à la réception d’une commande vs à son exécution physique réelle, et ce qu’il advient des mouvements déjà tamponnés lors d’une pause.
- Extraction d’échantillons de trames annotés et nettoyés pour alimenter le rejeu de `M3` (les captures brutes lourdes restant hors Git ou ignorées), suivie de la désactivation propre de la capture sur le PC Windows.

## Hors périmètre

- Toute émission d’octet par FabSBP ou par un script tiers, et toute tentative de connexion directe depuis le Mac (`R-005` en `M4.1`).
- L’écriture du décodeur Rust et du faux contrôleur (`R-004` en `M3.2`).
- Tout essai d’usinage matière ou d’allumage broche non indispensable (les mouvements observés sous SB3 se font en l’air, zone dégagée).

## Dépendances

- `R-002` (`M1`) livré et accord explicite de passage au niveau d’autorité 1 (`PASSIVE OBSERVATION`).
- Séance supervisée de l’utilisateur sur le PC Windows SB3 à l’atelier pour enregistrer les traces.

## Critères d'acceptation

- Chaque capture est associée à un journal d’actions horodaté précis permettant de relier chaque geste dans SB3 aux octets observés.
- `docs/protocol/V2XX_WIRE_FORMAT.md` statue explicitement, preuves et niveaux de confiance (`CONFIRMED` à `UNKNOWN`) à l’appui, sur les 6 points critiques : cadrage/transport, acquittement vs exécution physique, télémétrie de position, comportement du tampon en pause, preuve d’immobilité et surcharge d’avance.
- FabSBP n’a émis aucun trafic vers le contrôleur (autorité niveau 1 respectée) et le poste Windows SB3 fonctionne nominalement une fois l’outil de capture coupé.

## Vérifications de l'utilisateur

- Exécuter sous SB3 la grille d’actions supervisées pendant l’enregistrement passif sur le PC Windows et transmettre les captures annotées.
- Vérifier le bon fonctionnement de SB3 après arrêt de la capture et valider l’analyse `docs/protocol/V2XX_WIRE_FORMAT.md` avant d’engager `M3`.
