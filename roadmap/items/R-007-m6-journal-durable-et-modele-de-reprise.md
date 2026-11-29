---
id: R-007
titre: "M6 — Journal durable et modèle de reprise"
resume: "Construire hors ligne le journal, les points de reprise et la reconstruction de l’état logique avant toute exécution de mouvement."
statut: idee
jalon: M6
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Persister hors ligne les identités et empreintes (`source`, `ExecutionPlan`, `MachineProfile`, versions), le cycle de vie des événements réellement distinguables selon `R-023` et les instantanés de `ProgramState`.
- Définir les classes d’incident, le modèle de confiance (`MachineState` / `JobSetupState`) et la structure `RecoveryPlan` ; trancher le moteur de persistance (ex. SQLite WAL) par ADR sans bloquer le flux temps réel.
- Reconstruire l’état sur interruption synthétique et produire une proposition de reprise inspectable, sans l’envoyer. Dépend de `R-006` (`M5`) et des conclusions protocole de `R-023` (`M4.2`).

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M6. Élément en statut `idee`.
