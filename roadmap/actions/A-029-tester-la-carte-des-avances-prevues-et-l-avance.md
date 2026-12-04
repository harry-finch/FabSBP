---
id: A-029
type: tester
titre: "Tester la carte des avances prévues et l’avance par dent (R-033)"
element: R-033
statut: a-faire
cree: 2026-12-04
par: agent
fait:
---

Ouvrir l’application en simulation (cd ui && npm run tauri dev), charger un .sbp (ex. tr9.sbp ou trophee.sbp), activer « Carte avances » dans le canevas 2D : vérifier l’affichage en mm/min (programmée vs prévue), la cause lisible hors couleur, le calcul de l’avance par dent (ex. 2400 mm/min, 2 dents, 12 000 tr/min = 0,10 mm/dent) et la mise à jour immédiate lors d’un changement de pourcentage d’avance ou de profil. Répondre « validé » ou signaler tout défaut.
