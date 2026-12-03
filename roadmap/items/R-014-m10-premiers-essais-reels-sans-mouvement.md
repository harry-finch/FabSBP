---
id: R-014
titre: "M10 — Premiers essais réels sans mouvement via CLI supervisé"
resume: "Exécuter depuis macOS, via le harnais CLI supervisé, des écritures contrôlées sans mouvement ni relais (0xF9, 0x81 avec restauration, et consigne RPM COM7 broche coupée)."
statut: livree
jalon: M10
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Avant d’autoriser le moindre mouvement d’axe depuis macOS, il faut prouver que le lien USB CP210x natif Rust (`nusb`) supporte des écritures bidirectionnelles contrôlées sans provoquer ni déplacement ni activation de relais, qu’il tient dans la durée sans décrochage ni mise en veille, et que le contrôleur revient dans un état parfaitement propre pour le PC Windows SB3.

## Inclus

- Transport CLI supervisé `LEVEL 3 — CONTROLLED NON-MOTION WRITES`, déverrouillé uniquement par option explicite (`--live-non-motion`) après lecture du protocole atelier dédié.
- Essai de tenue de liaison longue sur `COM6` (`0xE0` régulier pendant plusieurs minutes) avec anti-veille macOS (`caffeinate`) et journalisation des latences / erreurs éventuelles.
- Test d’écriture `0xF9` (configuration taille de bloc `192 B` sans envoi de bloc de mouvement) suivi de vérification `ST50` (aucun mouvement, sorties à `0x00`).
- Test d’écriture `0x81` sur `COM6` : lecture préalable des compteurs matériels `XYZ`, écriture d’une valeur test connue, relecture `ST50` confirmant la mise à jour exacte au pas près, puis **restauration automatique** des compteurs initiaux.
- Test optionnel sur `COM7` (`SpindleControl`, **clé broche impérativement sur `OFF`**) : lecture RPM `FC 0x03` (reg `0x0023`), écriture consigne test `FC 0x10` (reg `0x0280`, ex. `10 000 tr/min`), relecture `FC 0x03` confirmant la prise en compte, puis **restauration automatique** de la consigne initiale (ex. `12 000 tr/min`).
- Protocole d’essai atelier pas-à-pas `docs/protocol/TEST_PROTOCOL_M10.md` incluant la vérification finale de retour nominal sous Windows SB3.

## Hors périmètre

- **Aucune commande de sorties numériques `0xF0`** (pas d’activation de `OUT1` broche, `OUT4` ou aspiration ; réservé à `M15` / `R-019`).
- **Aucun flux de pas ni déplacement d’axe** (réservé à `M11` / `R-015`).
- Toute intégration dans l’interface graphique Tauri (`R-011`).

## Dépendances

- `R-005` (`M4.1` essai lecture seule macOS validé), `R-023` (`M4.2` arbitrage de viabilité validé) et `R-010` (`M8` livré).

## Critères d'acceptation

- Sans `--live-non-motion`, la commande échoue fermé (`AuthorityDenied`) avant d’ouvrir le port USB ; le module `LEVEL 3` ne peut émettre ni `0xF0` ni aucun bloc de mouvement.
- Sur machine réelle : `0xF9` et le cycle `0x81` (lecture → écriture → relecture `ST50` → restauration) réussissent à `±0 pas`, avec `OUT == 0x00` et zéro mouvement physique.
- Si `COM7` est testé (broche coupée) : le cycle `FC 0x03 → FC 0x10 → FC 0x03 → restauration` réussit avec CRC-16 valide et valeur restaurée vérifiée.
- La session prolongée ne perd aucun paquet et le retour sur le PC Windows SB3 est immédiatement nominal.

## Vérifications de l'utilisateur

- Exécuter à l’atelier le protocole `docs/protocol/TEST_PROTOCOL_M10.md` (broche coupée, sans fraise), transmettre le journal de sortie et confirmer l’absence totale de mouvement/relais ainsi que le retour nominal SB3.
