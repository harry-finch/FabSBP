---
id: A-027
type: tester
titre: "Vérifier les libellés de connexion, d’avance et de pause (FR/EN)"
element: R-040
statut: fait
cree: 2026-12-04
par: agent
fait: 2026-12-04
---

En simulation (mode Guidé, en français puis en anglais), comparer un fichier bloqué (« Départ bloqué »), un départ autorisé (« Prêt à démarrer »), une tâche en cours (« En cours d’exécution ») et une pause, en vérifiant que la connexion (« Contrôleur connecté » / « Contrôleur hors ligne ») et le mode (« Simulation » / « Machine réelle » / « Exécution à vide ») sont affichés séparément, et que PID démon / version IPC sont rangés dans le diagnostic Expert. Vérifier que le bandeau d’avance affiche « Avance » + pourcentage courant sans mention de jalon M4.2 dans l’infobulle. Demander une pause à deux progressions différentes (observer « Pause demandée » puis « Pause confirmée » avec le pourcentage réel du plan) puis tester un état de pause sans progression connue et vérifier l’omission du pourcentage. Répondre « validé » ou signaler tout défaut.

## Réponse

Validé en simulation par l’opérateur.
