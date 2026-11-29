# Décisions d’architecture (ADR)

Une décision d’architecture structurante par fichier, numérotée sur quatre chiffres (`0001-…`, `0002-…`), rédigée selon le gabarit [ADR-TEMPLATE.md](../../.agents/skills/project-documentation/assets/ADR-TEMPLATE.md).

## Règles

- Un ADR au statut `Acceptée` ne se réécrit pas : une nouvelle décision crée un nouvel ADR et marque l’ancien `Remplacée par ADR-XXXX`.
- Ne créer un ADR que pour un choix structurant (frontières, persistance, protocole, stratégie matériel).

## Index prévu

| Numéro | Sujet prévu | Jalon / Élément | Statut |
| --- | --- | --- | --- |
| `ADR-0001` | [Isolation processus démon ↔ interface et canal IPC local](ADR-0001-isolation-demon-et-ipc.md) | `M3.1` ([R-022](../../roadmap/items/R-022-m3-1-socle-du-workspace-rust-et-isolation-coeur.md)) | Proposée |
| `ADR-0002` | Stratégie contrôleur V2xx et porte de viabilité (`A/B/C/D`) | `M4.2` ([R-023](../../roadmap/items/R-023-m4-2-porte-de-viabilite-v2xx-et-arbitrage-d.md)) | À rédiger |
| `ADR-0003` | Persistance durable du journal et des points de reprise | `M6` ([R-007](../../roadmap/items/R-007-m6-journal-durable-et-modele-de-reprise.md)) | À rédiger |
