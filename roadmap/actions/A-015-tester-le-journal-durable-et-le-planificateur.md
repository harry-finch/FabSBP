---
id: A-015
type: tester
titre: "Tester le journal durable et le planificateur de reprise sûre (M6)"
element: R-007
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-02
---

Où : depuis la racine du projet. Quoi faire : relire `docs/recovery/RECOVERY_MODEL.md` et exécuter `cargo test -p fabsbp-journal` (survie à une ligne tronquée, refus si le `.sbp` ou le profil a changé, reprise guidée obligatoire après perte de confiance physique vs reprise rapide uniquement après crash UI). Quoi répondre : « M6 validé » ou remarques éventuelles sur la procédure de reprise.

## Réponse

M6 validé par l'utilisateur le 2 décembre 2026, feu vert pour enchaîner sur M8 hors ligne.
