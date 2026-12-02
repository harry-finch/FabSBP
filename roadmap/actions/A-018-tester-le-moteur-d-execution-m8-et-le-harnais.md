---
id: A-018
type: tester
titre: "Tester le moteur d'exécution M8 et le harnais CLI simulé"
element: R-010
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Où : depuis la racine du projet. Quoi faire : lancer cargo test --workspace (33 tests) puis tester les 3 scénarios CLI : (1) cargo run -p fabsbp-cli -- sim run tests/fixtures/sbp/atelier/trophee.sbp --override 80 --pause-at 25 --jog-during-pause, (2) cargo run -p fabsbp-cli -- sim run tests/fixtures/sbp/atelier/tr9.sbp --work-x 50 (vérifier le blocage hors plateau), (3) cargo run -p fabsbp-cli -- sim run tests/fixtures/sbp/atelier/contour-1.sbp --inject-fault disconnect --fault-at 15 --journal /tmp/test-m8.ndjson. Quoi répondre : « M8 validé » et si tu souhaites enchaîner hors ligne sur M9.1 (Tauri v2 + démon isolé).

## Réponse

M8 validé par l'utilisateur le 2 décembre 2026, feu vert pour pousser sur origin.
