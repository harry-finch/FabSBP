---
id: A-025
type: tester
titre: "Vérifier l’adaptation des panneaux par phase et l’épinglage du jog"
element: R-038
statut: fait
cree: 2026-12-04
par: agent
fait: 2026-12-04
---

Lancer l’interface (cd ui && npm run tauri dev ou npm run dev) en mode Guidé. Passer de Préparation à Usinage puis à Pause : vérifier que Origines, Aller aux coordonnées et Déplacements manuels se replient par défaut pendant l’exécution, que l’opération, l’avance, les coordonnées et Pause/Stop restent en vue sans défilement, et qu’en Pause le bandeau d’état (et « Outil déplacé pendant la pause » après un jog) ressort tandis que les détails du fichier et du profil sont réduits. Épingler ensuite le jog ouvert, refaire le parcours, recharger l’application et vérifier que le choix persiste. Répondre « validé » ou signaler tout défaut.

## Réponse

Validé en simulation par l’opérateur.
