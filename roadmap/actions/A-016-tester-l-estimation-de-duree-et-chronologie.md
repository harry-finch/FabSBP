---
id: A-016
type: tester
titre: "Tester l'estimation de durée et chronologie sur les .sbp réels (M7)"
element: R-008
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-02
---

Où : depuis la racine du projet. Quoi faire : exécuter `cargo test -p fabsbp-sbp` et `cargo run -p fabsbp-cli -- sbp inspect tests/fixtures/sbp/atelier/contour-1.sbp` (ainsi que `tr9.sbp` et `trophee.sbp`) pour vérifier que les durées estimées (`04:26`, `05:34`, `01:58`), distances coupe/rapide et règles d'override sont cohérentes avec l'atelier. Quoi répondre : « M7 validé » ou ajustements souhaités sur les vitesses par défaut.

## Réponse

M7 validé par l'utilisateur le 2 décembre 2026, feu vert pour enchaîner sur M8 hors ligne.
