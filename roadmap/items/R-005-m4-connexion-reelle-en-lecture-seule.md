---
id: R-005
titre: "M4.1 — Connexion réelle en lecture seule"
resume: "Connecter FabSBP depuis macOS uniquement pour des requêtes dont l’innocuité et le caractère de lecture seule sont prouvés."
statut: livree
jalon: M4
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Établir depuis le Mac de test la première connexion USB directe vers le contrôleur ShopBot V2xx (`SHOPBOTCONTROLLER…`, `921 600 bps 8N1`) et optionnellement vers `SpindleControl` (`SPINDLECONTROL…`, `9 600 bps 8N1`) en **lecture seule stricte (`LEVEL 2 — READ-ONLY LIVE`)**, sans aucun mouvement ni basculement de sortie, tout en confirmant le retour nominal immédiat au PC Windows SB3.

## Inclus

- Énumération USB passive `LEVEL 0` (`list_shopbot_usb_devices`, CLI `fabsbp probe list`) classant les interfaces `0x10C4:0x83C4` par numéro de série USB sans jamais ouvrir de périphérique.
- Module pur Rust sans `unsafe` [crates/fabsbp-protocol/src/live_readonly.rs](../../crates/fabsbp-protocol/src/live_readonly.rs) sur `nusb 0.2` (IOKit natif macOS sans pilote noyau) ne pouvant émettre que les trois requêtes prouvées en lecture seule en `M2` : `0x80 40` (`ReadIdentity64`), `0xE0` (`PollStatus` → `ST50`) et Modbus RTU `FC 0x03` reg `0x0023` (`RPM`).
- Fermeture propre `IFC_ENABLE = 0` sur `Drop` et blocage anti-veille macOS RAII (`caffeinate -i -w <pid>`) pendant la session connectée.
- Sous-commande CLI `fabsbp probe read-only --live-read-only [--polls N] [--interval-ms MS] [--include-spindle]` affichant en direct les basculements d’entrées (`IN1`–`IN4` + octets bruts `IN_lo`/`IN_hi` pour relever `IN5`).
- Protocole d’essai atelier pas-à-pas [docs/protocol/TEST_PROTOCOL_M4_1.md](../../docs/protocol/TEST_PROTOCOL_M4_1.md).

## Hors périmètre

- Toute commande de mouvement, d’écriture de sorties (`0xF0`), d’écriture de registres (`0x81`, `0xF9`) ou d’écriture RPM (`FC 0x10`) — impossibles par construction dans `live_readonly.rs`.
- L’arbitrage formel de viabilité `M4.2` (`R-023`) et le moteur d’exécution `M8` (`R-010`).

## Dépendances

- `R-003` (`M2` livré : [docs/protocol/V2XX_WIRE_FORMAT.md](../../docs/protocol/V2XX_WIRE_FORMAT.md)) et `R-004` (`M3.2` livré : codecs `V2xx` + `Modbus RTU`).

## Critères d'acceptation

- `fabsbp probe list` s’exécute proprement hors machine (`LEVEL 0`) sans ouvrir d’interface USB.
- Sans `--live-read-only`, `fabsbp probe read-only` échoue fermé (`AuthorityDenied`) avant tout accès USB.
- Lors de l’essai réel atelier sur macOS : identité `PRSS052016I2S…` lue, `fw == 222`, `OUT == 0x00`, positions `XYZ` stationnaires, basculement `IN1` (platine Z) observé en direct, zéro mouvement / zéro clic de relais, et retour nominal confirmé sur Windows SB3.
- `R-005` reste `en-cours` tant que l’opérateur n’a pas réalisé et rapporté l’essai réel.

## Vérifications de l'utilisateur

- Exécuter [docs/protocol/TEST_PROTOCOL_M4_1.md](../../docs/protocol/TEST_PROTOCOL_M4_1.md) à l’atelier (action `A-017`), coller la sortie terminal (`probe list`, bilan `probe read-only` et basculements d’entrées) et confirmer l’absence totale de mouvement ainsi que le retour nominal sous SB3.
