---
id: A-020
type: tester
titre: "Tester le poste de conduite M9.2 branché au moteur M8 (vrais .sbp, débordement rouge, ETA, pause/jog et reprise)"
element: R-024
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Où : sur macOS depuis la racine du projet. Quoi faire : (1) arrêter un éventuel ancien démon M9.1 puis compiler et lancer `pkill -f fabsbp-daemon || true; cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev`, (2) cliquer sur « Ouvrir .sbp… » (ou sur tr9.sbp / contour-1.sbp / trophee.sbp) pour voir la vraie géométrie sur le plateau 600 × 1200 mm et sa durée M7, (3) déplacer X0 vers 50 mm sur tr9.sbp pour constater le surlignage rouge hors plateau et le blocage du bouton Lancer, (4) replacer X0 à 10 mm, cliquer Lancer, jouer avec le Feed override, faire Pause → Jog → constater le verrou de ré-entrée → Préparer ré-entrée → Reprendre, (5) activer le mode Expert et cliquer sur « Panne USB » pour constater le vrai RecoveryPlan M6 issu du journal durable. Quoi répondre : « M9.2 validé » et préciser si tu veux enchaîner sur M9.4 (vue 3D) ou M9.3 (profil).

## Réponse

M9.2 validé par l'utilisateur le 2 décembre 2026 après correctif X0/Y0 (`ec822b0`), feu vert pour enchaîner sur M9.4 (prévisualisation 3D).
