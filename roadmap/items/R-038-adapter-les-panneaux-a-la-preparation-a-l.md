---
id: R-038
titre: "Adapter les panneaux à la préparation, à l’exécution et à la pause"
resume: "Replier les commandes manuelles peu utiles pendant l’exécution, mémoriser les panneaux épinglés et garder Pause et Stop à leur place."
statut: livree
cree: 2026-12-04
maj: 2026-12-04
livree: 2026-12-04
---
Dans le poste à trois colonnes, utiliser les sections repliables existantes et conserver l’ordre de leurs titres. Le mode Guidé propose les ouvertures suivantes au premier affichage de chaque phase.

- En préparation, mettre en avant l’étape à faire et son réglage. Si Z0 manque, montrer le choix entre dessus du brut et martyr. Résumer les étapes acquises sur une ligne en distinguant le référencement machine XY, X0 et Y0.
- Pendant l’exécution, replier par défaut « Origines », « Aller aux coordonnées » et « Déplacements manuels ». Garder en vue la trajectoire, l’opération, le temps restant, l’avance, les coordonnées Travail et Machine et la provenance de la position.
- En pause, mettre en avant l’état de la pause. Si l’outil a été déplacé, faire ressortir « Outil déplacé pendant la pause » et l’action existante de préparation de la reprise. Réduire les détails du fichier et du profil.
- Respecter les préférences d’ouverture déjà mémorisées. Permettre de garder le jog épinglé ouvert d’une phase à l’autre. Pause et Stop restent au même emplacement indépendamment des panneaux ouverts.

**Vérification en simulation.** Passer de Préparation à Usinage puis à Pause. Repérer l’opération, l’avance et Pause sans défilement. Refaire le parcours avec le jog épinglé et vérifier que le choix persiste à la réouverture. [Sections repliables](../../ui/src/components/Section.svelte) · [Poste de conduite](../../ui/src/App.svelte) · [Bandeau de reprise](../../ui/src/components/WorkspaceScenarios.svelte)
