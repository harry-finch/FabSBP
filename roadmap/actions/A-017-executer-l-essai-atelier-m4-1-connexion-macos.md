---
id: A-017
type: tester
titre: "Exécuter l'essai atelier M4.1 (connexion macOS lecture seule LEVEL 2)"
element: R-005
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-03
---

Où : à l'atelier sur le Mac branché au contrôleur V2xx (broche OFF, sans fraise, SB3 fermé sur le PC Windows). Quoi faire : suivre `docs/protocol/TEST_PROTOCOL_M4_1.md` — lancer `cargo run -p fabsbp-cli -- probe list`, puis `cargo run -p fabsbp-cli -- probe read-only --live-read-only --polls 40 --interval-ms 250` en touchant brièvement la platine Z (`IN1`) et si possible `IN5`, puis optionnellement `--include-spindle` si le 2e câble USB est branché, et enfin rebrancher sur Windows pour vérifier le retour nominal SB3. Quoi répondre : coller la sortie terminal (`probe list` + bilan `probe read-only` + lignes `BASCULEMENT ENTRÉE`) et confirmer zéro mouvement / retour SB3 OK.
