---
id: R-040
titre: "Clarifier les libellés de connexion, d’avance et de pause"
resume: "Réserver « Prêt à démarrer » au départ autorisé, simplifier le libellé d’avance et afficher la progression connue lors d’une pause."
statut: livree
cree: 2026-12-04
maj: 2026-12-04
livree: 2026-12-04
---
- En mode Guidé, nommer séparément la connexion (« Contrôleur connecté » ou « Contrôleur hors ligne ») et la disponibilité du départ. Réserver « Prêt à démarrer » à un nouveau départ autorisé. Afficher l’état d’exécution ou de pause lorsqu’il s’applique.
- Garder visibles « Simulation », « Machine réelle » ou « Exécution à vide » selon l’état. Ranger le numéro de processus du démon et la version IPC dans le diagnostic Expert.
- Remplacer « Avance (conditionnel M4.2) » par « Avance » suivi du pourcentage courant. Retirer aussi la mention de jalon de l’infobulle. Conserver les commandes de réglage et de retour à 100 %.
- Afficher « Pause demandée » pendant l’attente et « Pause confirmée » uniquement lorsque l’état d’exécution le permet. Remplacer le « 64,2 % » fixe par la progression connue du plan. Si elle est indisponible, omettre le pourcentage. Appliquer les libellés français et anglais dans les vues correspondantes.

**Vérification en simulation.** Comparer un fichier bloqué, un départ autorisé et une tâche en cours. Demander une pause à deux progressions différentes puis vérifier le cas où la progression est indisponible. Le message suit l’état et la valeur disponibles dans chaque cas. [Barre d’état et messages](../../ui/src/App.svelte) · [Affichage de l’avance](../../ui/src/components/ProgressFooter.svelte) · [Libellés français](../../ui/src/lib/locales/fr.ts)
