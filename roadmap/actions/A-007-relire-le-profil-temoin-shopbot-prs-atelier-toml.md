---
id: A-007
type: valider
titre: "Relire le profil témoin shopbot-prs-atelier.toml et les règles d'invalidation"
element: R-009
statut: fait
cree: 2026-11-29
par: agent
fait: 2026-12-01
---

Où : profiles/shopbot-prs-atelier.toml (testable via `cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml`) et crates/fabsbp-profile/src/. Quoi faire : vérifier que la structure du profil correspond bien à la ShopBot PRS (broche VFD, fins de course XY uniquement, platine Z, asservissement d'aspiration désactivé tant que non câblé, marqueurs placeholder explicites) ainsi que les règles d'invalidation de confiance (changement d'outil -> Z seul ; coupure/E-Stop/USB -> tout). Quoi répondre : « R-009 validé » ou indiquer les ajustements souhaités.

## Réponse

Profil machine rev 2 et règles d'invalidation validés par l'utilisateur.
