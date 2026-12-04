---
id: R-039
titre: "Expliquer chaque blocage là où l’opérateur peut agir"
resume: "Donner une explication complète dans le guidage, un rappel court près de Démarrer et un accès direct au réglage concerné. Garder les alarmes actives visibles."
statut: livree
cree: 2026-12-04
maj: 2026-12-04
livree: 2026-12-04
---
Réutiliser le guidage de préparation et ses motifs de blocage. Afficher l’explication complète une seule fois, avec la situation attendue, la situation constatée et l’action utile.

- Pour une discordance Z0, afficher par exemple « Le fichier attend Z0 sur le dessus du brut. Z0 est actuellement établi sur le martyr. » Le lien « Revoir la référence Z » ouvre le réglage. Le palpage exige ensuite son propre geste explicite.
- Près de Démarrer, afficher le rappel « Z0 à revoir ». Dans l’indicateur de confiance, conserver la surface établie. Donner accès aux autres motifs par « Voir les 2 autres blocages », avec le nombre réel de motifs distincts.
- Donner la priorité à une alarme active et en conserver un signal lisible lorsque « Messages & diagnostic » est replié. Le journal garde le détail des événements.

**Vérification en simulation.** Présenter une discordance Z0 et deux autres motifs. Vérifier le compteur, ouvrir le réglage depuis l’explication et constater que Démarrer reste bloqué tant qu’un motif subsiste. Replier Messages pendant une alarme et vérifier que son signal reste visible. [Guidage](../../ui/src/components/WorkflowChecklist.svelte) · [Commande Démarrer](../../ui/src/components/SafetyCluster.svelte) · [Messages](../../ui/src/components/Alerts.svelte)
