---
id: A-014
type: tester
titre: "Tester le rejeu protocole V2xx/Modbus et le faux contrôleur (M3.2)"
element: R-004
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-01
---

Où : depuis la racine du projet. Quoi faire : lancer `cargo test --workspace` (22 tests, dont le rejeu automatique des 8 captures M2) puis `cargo run -p fabsbp-cli -- protocol replay docs/protocol/collecte-m2/captures/04-sbp-air-nominal.pcapng` (et 07-xy0.pcapng, 08-spindle.pcapng) pour constater la vérification des 507 blocs COM6 et des 24 trames Modbus RTU COM7. Quoi répondre : « M3.2 validé » et préciser si tu préfères enchaîner hors ligne (M6 journal + M7 ETA) ou préparer M4.1 (sonde macOS lecture seule LEVEL 2).

## Réponse

M3.2 validé par l'utilisateur, feu vert pour pousser, avancer hors ligne (M6 + M7) puis préparer la sonde lecture seule M4.1 pour demain matin.
