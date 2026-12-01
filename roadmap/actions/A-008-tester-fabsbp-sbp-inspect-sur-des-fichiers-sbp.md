---
id: A-008
type: tester
titre: "Tester fabsbp sbp inspect sur des fichiers .sbp réels de l'atelier"
element: R-006
statut: fait
cree: 2026-11-29
par: agent
fait: 2026-12-01
---

Où : depuis la racine du projet via `cargo run -p fabsbp-cli -- sbp inspect <chemin-vers-ton-fichier.sbp>` (ou déjà sur les jeux synthétiques `tests/fixtures/sbp/synthetic/01-contour-metrique.sbp` et `02-poche-pouces-relatif.sbp`). Quoi faire : lancer la commande sur tes fichiers .sbp habituels (dès qu'ils sont récupérés en M1/A-005 ou si tu en as déjà sur ton Mac), vérifier les bornes XYZ (en mm), les vitesses, pauses, appels C2/C3/C6/C7 et signaler toute commande FAO légitime qui serait encore rejetée. Quoi répondre : « R-006 validé » ou coller la sortie / les commandes à ajouter.

## Réponse

Compilateur fabsbp-sbp-0.2 sur corpus VCarve atelier validé par l'utilisateur.
