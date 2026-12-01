---
id: A-011
type: decider
titre: "Choisir l'agencement du poste de conduite M7B (Variante A vs Variante B)"
element: R-027
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-01
---

Où : maquette interactive dans ui/ (lancer `cd ui && npm run dev` puis ouvrir http://localhost:5173, ou via le bouton Tester dans FabBoard) et synthèse dans docs/UX_ARCHITECTURE.md. Quoi faire : comparer en direct Variante A (Cockpit 3 colonnes Fab, arrêts épinglés à droite) et Variante B (Pupitre panoramique 2 colonnes + bandeau supérieur fixe coordonnées/confiance/arrêts), en thème sombre et clair et dans les états Prêt / Usinage / Pause / Alarme (touche V pour basculer). Quoi répondre : « Variante A », « Variante B », ou le panachage souhaité avant que je développe les 7 scénarios complets et les 4 schémas techniques.

## Réponse

Variante A retenue. Demandes opérateur : (1) envoi de la fraise à des coordonnées précises X/Y/Z, (2) définition manuelle séparée de X0, Y0 et Z0, (3) bouton manuel marche/arrêt aspiration sur sortie contrôleur, (4) choix Brut vs Plateau lors du Z0 avec indicateur visible, (5) correction du plateau réel à X=600 mm × Y=1200 mm.
