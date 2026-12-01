---
id: R-004
titre: "M3.2 — Rejeu du protocole et faux contrôleur"
resume: "Créer le lecteur de captures, les jeux d’essai et un contrôleur V2xx simulé déterministe pour tester le pilote sans machine."
statut: livree
jalon: M3
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Implémenter dans `fabsbp-protocol` les codecs binaires typés établis en `M2` (`V2XX_WIRE_FORMAT.md`), le lecteur hors ligne de captures `USBPcap` et un faux contrôleur V2xx + broche Modbus RTU déterministe (avec injection de pannes) afin de valider intégralement le pilote et le futur moteur `M8` sans jamais toucher au matériel réel.

## Inclus

- Codecs typés sans `unsafe` dans `crates/fabsbp-protocol` pour **`COM6` V2xx (fw `222`)** : commandes 6/38 octets (`0xE0`, `0x80`, `0x81`, `0xF0`, `0xF9`, etc.), statut `ST50` (50 octets : firmware, entrées `IN1`–`IN4`, compteurs matériels 32 bits `X, Y, Z`, compteur total de pas, miroir sorties), acquittements `ACK6` (tampon 8 emplacements), blocs de mouvement `128`/`192`/`1024` octets avec somme de contrôle `SUM mod 256` et décodeur complet du bytecode de pas (incluant `0x40` arrêt matériel sur entrée et pas bi-axe `0x03`/`0x05`).
- Codec typé **`COM7` `SpindleControl` Modbus RTU** (`9 600 bps 8N1`, esclave `0x01`, CRC-16/MODBUS, lecture RPM registre `0x0023` FC `0x03`, écriture RPM registre `0x0280` FC `0x10`).
- Lecteur hors ligne pur Rust des captures `USBPcap` (`.pcap` / `.pcapng`) permettant de rejouer et vérifier 100 % des trames réelles de `M2` (507/507 sommes de contrôle `COM6`, 5/5 CRC-16 `COM7`, comptage de pas à `±0 pas`), plus commande CLI `fabsbp protocol replay <fichier.pcapng>`.
- Abstraction de transport et **faux contrôleur déterministe** (`FakeV2xxController` + `FakeSpindleModbus`) modélisant explicitement la machine d’états pilote (`Disconnected`, `ConnectedIdle`, `Streaming`, `Paused`, `Faulted`), la distinction `ControllerBuffered` (`ACK6`) vs `ExecutionConfirmed` (`ST50`), l’arrêt matériel sur entrée (`IN1`/`IN2`/`IN3`) et l’injection de pannes (déconnexion, checksum corrompu, coupure `IN4`).

## Hors périmètre

- Toute ouverture de périphérique USB réel ou envoi d’octet vers la ShopBot (`R-005` en `M4.1`, niveau d’autorité 2).
- Le générateur de trajectoires / rampes de pas depuis un `ExecutionPlan` (`R-010` en `M8`).
- Toute dépendance d’interface graphique.

## Dépendances

- `R-003` (`M2` — spécification empirique `docs/protocol/V2XX_WIRE_FORMAT.md`) et `R-022` (`M3.1` — workspace Rust) livrés.

## Critères d'acceptation

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent sans erreur ni avertissement.
- Les tests unitaires valident tous les échantillons de `docs/protocol/samples/m2-annotated-samples.json`, le faux contrôleur V2xx (mouvements, arrêt sur `IN1`/`IN2`/`IN3`, `0x81`, `0xF0`, injection de pannes), le faux variateur Modbus RTU `COM7`, et la commande `fabsbp protocol replay` valide les 8 captures locales `M2` avec `507/507` sommes de contrôle exactes et `0` erreur.
- L’autorité matérielle demeure strictement à `LEVEL 0 — OFFLINE ONLY` pour tout code exécuté.

## Vérifications de l'utilisateur

- Exécuter `cargo test --workspace` et `cargo run -p fabsbp-cli -- protocol replay docs/protocol/collecte-m2/captures/04-sbp-air-nominal.pcapng` (et `07-xy0.pcapng`, `08-spindle.pcapng`) pour constater le rejeu déterministe des captures atelier avant de passer à `M4.1`.
