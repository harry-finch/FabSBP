# État du projet

**Cadrage adopté : v1.2, le 29 novembre 2026.** Premier jalon prévu : M0 ; aucun jalon achevé ou validé. Voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Prompts et pile complète de skills (métier, protocole, sécurité et UX/UI Svelte 5 / Tauri v2) présents ; aucun code applicatif, `Cargo.toml` ou `package.json` dans l’inventaire local. |
| Feuille de route | 26 éléments actifs (`R-013` écarté) sur 21 jalons (`M0` à `M17`, avec porte V2xx en `M4.2`, maquette interactive UX/UI en `M7B` avant `M8`, `M10`–`M11` avant `M9`–`M9A` et découpage de `M3`, `M9` et `M12`). **8 éléments `specifiee`** (`R-001`, `R-002`, `R-003`, `R-022`, `R-023`, `R-006`, `R-009`, `R-027`), 18 en `idee`. |
| Architecture | Intentions décrites par le prompt ; essais initiaux prévus depuis macOS avec PC Windows SB3 dédié conservé comme référence intacte ; matériel atelier déclaré (broche VFD, fins de course XY uniquement, platine Z, futur asservissement d’aspiration). |
| Git | Dépôt local sur la branche `fabboard/mise-d-equerre` ; intégration à `main` et création du dépôt GitHub public `FabSBP` prévues en [R-001](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md). |
| Version à essayer | Aucune application, compilation ou adresse locale disponible. |
| Identité FabBoard | Figure `gantry` validée (`A-001`), couleur `#38BDF8` (cyan atelier), agent principal `agy`, double licence retenue `MIT OR Apache-2.0`. |
| Tests | Aucun test applicatif exécutable en l’absence de code ; contrôle documentaire par `fabboard roadmap lint`. |
| Vérifié | Inventaire local, mise d’équerre validée (`A-001`, `A-002`), restructuration à 26 éléments actifs et validation de 8 spécifications contrôlées par FabBoard le 29 novembre 2026. |
| Non vérifié | Protocole V2xx, énumération USB macOS, cotes et câblage exacts du matériel, compatibilité réelle, mouvements, broche, reprise et performances. Aucun essai machine réalisé. |
| Autorité matérielle | Niveau 0 : travail documentaire hors ligne uniquement ; aucune commande au contrôleur. |

## Points ouverts

- Les 18 éléments actifs des vagues suivantes (`M3.2`, `M4.1`, `M6`, `M7`, `M8`, `M10`, `M11`, `M9`–`M9A`, `M12`–`M17`) restent au statut `idee` pour être spécifiés sur preuves réelles (notamment après `M2` et `M4.2`).
- Tauri et Svelte/TypeScript restent à valider vis-à-vis de l’isolation démon/UI (`R-022` et `R-011`).

## À suivre

Prêt à démarrer le jalon `M0` ([R-001 — Socle du dépôt et plan de recherche](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md)). Aucune action utilisateur en attente.
