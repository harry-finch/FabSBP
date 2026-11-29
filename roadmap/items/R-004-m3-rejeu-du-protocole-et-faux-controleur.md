---
id: R-004
titre: "M3.2 — Rejeu du protocole et faux contrôleur"
resume: "Créer le lecteur de captures, les jeux d’essai et un contrôleur V2xx simulé déterministe pour tester le pilote sans machine."
statut: idee
jalon: M3
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Implémenter le décodeur des captures issues de `R-003` (`M2`), les jeux d’essai déterministes et l’abstraction de transport (compatible macOS et Windows).
- Construire le faux contrôleur V2xx reproduisant fidèlement le cadrage, les acquittements et les états réellement observés en `M2` (sans inventer de comportements non prouvés).
- Dépend de `R-003` (`M2`) et `R-022` (`M3.1`). Aucune commande réelle de FabSBP vers la machine ; niveau 1 au maximum.

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M3. Élément en statut `idee`, à spécifier après les captures de `M2`.
