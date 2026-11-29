# Consignes pour les agents

> Ce fichier est repris dans CLAUDE.md.

FabSBP est un projet d’application autonome de pilotage ShopBot V2xx et d’exécution directe de fichiers OpenSBP (`.sbp`), hors édition FAO. Rust est le langage prévu ; Tauri et Svelte/TypeScript restent des candidats à valider. Lire [README.md](README.md), [STATUS.md](STATUS.md) et [FABSBP_MASTER_PROMPT_v1.2.md](FABSBP_MASTER_PROMPT_v1.2.md) avant de modifier le projet.

## Skills à utiliser (`.agents/skills/`)

- `fab-roadmap` : spécifications, suivi des éléments et actions attendues de l’utilisateur.
- `project-documentation` : README, consignes d’agent, état et documentation du projet.
- `github-upstream-workflow` : dépôt GitHub et publication ; utiliser la copie locale FabSBP, conservée volontairement plutôt que celle de la bibliothèque dédiée à un fork ivaCAM.
- `fabsbp-architecture` : frontières des sous-systèmes, états, profils et isolation des processus.
- `v2xx-protocol-research` : recherche V2xx et classement des preuves.
- `v2xx-controller-driver` : pilote après établissement du comportement du protocole.
- `sbp-interpreter` : syntaxe, sémantique et compilation OpenSBP.
- `job-execution-engine` : plan, file et cycle d’exécution.
- `recovery-journal` : journal durable, confiance des états et plans de reprise.
- `job-time-estimation` : progression et temps issus du plan.
- `interactive-runtime-control` : pause, intervention manuelle, avance et télémétrie.
- `machine-safety-validation` : protocoles d’essai et passage des niveaux d’autorité matérielle.
- `professional-workshop-ui` avec `controller-ux-ui` : toute création ou modification d’interface opérateur.
- `fab-illustration-system` avec `hairline-create` ou `hairline-adopt` : figure de la carte et futures illustrations ; ne jamais modifier le moteur Hairline.

## Feuille de route

La feuille de route est dans `roadmap/`, lue par FabBoard. `ROADMAP.md` est généré : ne jamais le modifier à la main. Suivre [fab-roadmap](.agents/skills/fab-roadmap/SKILL.md) pour spécifier, tenir les statuts et créer une action quand on attend l’utilisateur. Lire les réponses des actions au début de chaque session et exécuter `fabboard roadmap lint` avant chaque commit.

## Règles

- La v1.2 est le cadrage de référence adopté par l’utilisateur. Le prompt antérieur et `TREE.txt` restent historiques ; leur présence ne prouve aucune réalisation.
- Une session de mise d’équerre organise le projet ; elle ne lance pas le « Start now » du prompt, ne livre pas M0 et ne publie rien. Les travaux d’un jalon commencent après validation de sa spécification ; chaque passage au suivant attend l’accord explicite prévu par le prompt.
- Respecter le niveau d’autorité matérielle explicitement accordé pour le jalon. Ne jamais l’élargir à partir d’un test logiciel réussi, d’un acquittement ou d’une case cochée. Ne revendiquer un essai matériel que si un opérateur l’a réalisé.
- Distinguer `ProgramState`, `ControllerState`, `MachineState`, `JobSetupState` et `ExecutionState`. Une position logique connue ne prouve pas une position physique fiable.
- FabSBP établit l’état machine et exécute directement des fichiers `.sbp` standard sans dépendre d’aucun logiciel de FAO particulier (les mentions d’interopérabilité FAO du prompt v1.2 ont été retirées). Origine XY et référence Z sont distinctes.
- La progression vient du plan d’exécution, jamais du nombre de lignes. Une reprise produit un plan réconcilié avec la confiance physique, jamais un simple saut à la dernière ligne.
- Distinguer événement envoyé, acquitté et confirmé uniquement si les preuves du protocole le permettent. Ne pas assimiler acquittement et exécution physique, ni présenter une position calculée comme une mesure.
- Pour toute affirmation sur le protocole, le matériel ou la reprise, conserver sa source et son classement : confirmé, fortement inféré, hypothèse ou inconnu. Une implémentation ne transforme pas une hypothèse en preuve.
- La documentation stable, les protocoles, les essais et les décisions significatives conservent leur traçabilité : architecture dans `docs/ARCHITECTURE.md`, sécurité dans `docs/SAFETY.md`, recherche dans `docs/protocol/`, reprise dans `docs/recovery/`, décisions dans `docs/adr/` lorsque ces documents seront créés au jalon concerné. Ne pas multiplier `STATUS.md` et `ROADMAP.md` sous `docs/`.
- Mettre à jour la documentation dans le même changement que le comportement. Ne pas déclarer une étape livrée sur la seule base de tests automatiques.

## Commandes

Depuis la racine du projet :

```sh
fabboard show . --json
fabboard action list
fabboard skills status
fabboard roadmap lint
fabboard roadmap render
fabboard doctor .
git status --short
```

Aucune commande de compilation, de test applicatif ou de lancement n’est définie tant que le code et ses manifestes n’existent pas. Pour les contrôles d’illustration, suivre les commandes de la skill `hairline-create` depuis `branding/illustrations/`.
