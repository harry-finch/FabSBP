---
id: A-021
type: tester
titre: "Tester la prévisualisation 3D des trajectoires (M9.4)"
element: R-030
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Dans l'application bureau macOS (cd ui && npm run tauri dev) :
1. Cliquer sur 3D dans l'en-tête du canevas trajectoire (bascule instantanée 2D / 3D).
2. Tester la souris (orbite clic gauche, déplacement clic droit, zoom molette) et les vues rapides Iso, Dessus, Face XZ, Côté YZ et Recadrer.
3. Charger tr9.sbp (72 arcs, Plateau / martyr) puis trophee.sbp (Dessus du brut) et basculer volontairement la surface Z0 (Dessus du brut <-> Plateau / martyr) pour vérifier l'alerte rouge immédiate des plongées sous le martyr (Z < -1 mm) et le positionnement du volume brut.
4. Déplacer l'origine X0 / Y0 pour vérifier le surlignage rouge hors plateau 600 × 1200 mm et que le cône outil reste à la position physique.
5. Tester les bascules Brut / Rapides, l'exécution simulée (trajectoire faite verte vs prévue bleue + cône outil en mouvement) et le thème sombre / clair.
