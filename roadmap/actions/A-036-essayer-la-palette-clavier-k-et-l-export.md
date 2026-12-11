---
id: A-036
type: tester
titre: "Essayer la palette clavier (⌘K) et l’export diagnostic en simulation (R-028)"
element: R-028
statut: a-faire
cree: 2026-12-07
par: agent
fait:
---

Lancer l’application bureau en mode simulation (cd ui && npm run tauri dev). 1) En mode Guidé, ouvrir la palette avec ⌘K, taper « palper » et valider par Entrée : vérifier que le panneau Référence Z s’ouvre et reçoit le focus sans lancer aucun mouvement, et que les entrées V2xx (ST50, COM7, tampon, export JSON) restent masquées tandis qu’une alarme active et son motif sont consultables. 2) Passer en mode Expert, rouvrir ⌘K, inspecter les diagnostics ST50 / consigne COM7 / tampon 8 emplacements, puis lancer « Exporter le rapport de diagnostic (JSON) » et vérifier que le fichier indique le mode (simulation vs machine), la source et la fraîcheur (ou l’absence honnête de trame en simulation), sans chemin personnel ni secret. Répondre si le parcours clavier et le rapport JSON sont conformes.
