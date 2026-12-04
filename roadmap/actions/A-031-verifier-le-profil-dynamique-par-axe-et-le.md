---
id: A-031
type: tester
titre: "Vérifier le profil dynamique par axe et le comparateur look-ahead hors ligne (R-035)"
element: R-035
statut: a-faire
cree: 2026-12-04
par: agent
fait:
---

Relire les limites par axe (mm/min, mm/s², mm/s³) dans profiles/shopbot-prs-atelier.toml et les résultats hors ligne (diagonale XYZ, rayons R=5 vs R=30, tangence droite-arc, 180 vs 181 segments colinéaires + pause frontière, comparaison trapézoïdale vs rampe en S) via cargo test -p fabsbp-daemon --test r033_r034_r035_motion_quality. Répondre « validé » ou indiquer les ajustements souhaités avant M14 / R-036.
