---
id: A-023
type: tester
titre: "Tester les routines atelier avant tâche, changement d'outil et fin de tâche (M9A)"
element: R-012
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Redémarrer le démon compilé puis lancer l'app bureau macOS :
  pkill -f fabsbp-daemon || true
  cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev
À vérifier :
1. Charger tr9.sbp (Plateau / martyr) : le panneau « Routines atelier (avant · outil · fin) » affiche la checklist réelle (XY, X0/Y0, Z0, Fraise/bridage, Aspiration OUT5) et bloque Démarrer tant qu'une étape manque (ex. aspiration non allumée) ou si Z0 est en discordance (Dessus brut vs Plateau).
2. Exécuter les étapes manquantes + ouvrir un schéma (bouton Schéma) puis vérifier que Démarrer se déverrouille et que chaque étape est horodatée dans Journal.
3. Onglet « Outil » -> cliquer « Déclarer un changement d'outil (invalide Z0 seul) » : vérifier que Z0 passe immédiatement en Invalidé tandis que XY Home et X0/Y0 restent verts, puis dérouler la séquence (Arrêt broche -> SafeZ -> Position changement d'outil -> Confirmation -> Palpage Z -> Fraise/bridage) en observant la tête bouger en 2D/3D.
4. Onglet « Fin » -> cliquer « Exécuter toute la séquence fin de tâche » : vérifier arrêt broche, dégagement SafeZ, déplacement vers la position de parcage et arrêt aspiration.
5. Dans l'inspecteur Profil, vérifier l'éditeur de routines (réordonner / ajouter une étape avec niveau d'autorité L0/L5/L7, positions changement d'outil / parcage) et que choisir « Fin de course Z haut » sans capteur Z actif est bloqué par PROF-010.
