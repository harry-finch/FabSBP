---
id: A-019
type: tester
titre: "Tester l'application bureau Tauri v2 et la résilience du démon isolé (M9.1)"
element: R-011
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Où : sur macOS depuis la racine du projet. Quoi faire : (1) lancer `cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`, (2) vérifier dans la barre d'état en bas que la fenêtre s'ouvre sans bloquer machine éteinte et affiche `Démon #<PID> · IPC v1` et `V2xx : Hors ligne · COM7 : Hors ligne`, (3) activer le mode Expert, cliquer hors de la fenêtre et vérifier que `Arrêts blur` s'incrémente, (4) fermer la fenêtre Tauri et relancer `npm run tauri dev` pour constater que le même PID de démon est conservé (survie du démon isolé). Quoi répondre : « M9.1 validé » (ou signaler tout défaut) et préciser si tu veux enchaîner sur M9.2.

## Réponse

M9.1 validé par l'utilisateur le 2 décembre 2026, feu vert pour pousser et enchaîner sur M9.2.
