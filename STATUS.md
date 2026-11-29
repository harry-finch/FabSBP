# État du projet

**Jalon : M0 — Socle du dépôt et plan de recherche ([R-001](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md)), prêt à valider (`a-tester`, 29/11/2026).** Aucun jalon livré. Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Licences `MIT OR Apache-2.0`, documentation socle (`DEVLOG.md`, `docs/ARCHITECTURE.md`, `docs/SAFETY.md`, `docs/TESTING.md`, `docs/protocol/RESEARCH_PLAN.md`) et pile complète de skills présentes ; aucun code applicatif, `Cargo.toml` ou `package.json`. |
| Feuille de route | 26 éléments actifs (`R-013` écarté) sur 21 jalons (`M0` à `M17`). `R-001` (`M0`) est `a-tester` ; 7 autres éléments de la Vague 1 sont `specifiee` (`R-002`, `R-003`, `R-022`, `R-023`, `R-006`, `R-009`, `R-027`), 18 en `idee`. |
| Architecture | Frontières conceptuelles, 5 domaines d’état, `MachineProfile` et pipeline OpenSBP documentés dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ; essais initiaux prévus depuis macOS avec PC Windows SB3 dédié conservé intact. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche `main` alignée et branche de travail active `research/v2xx-protocol` poussées. |
| Version à essayer | Aucune application, compilation ou adresse locale disponible (jalon documentaire M0). |
| Identité FabBoard | Figure `gantry` validée (`A-001`), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Aucun test applicatif exécutable ; contrôles documentaires et FabBoard (`fabboard roadmap lint`, `fabboard skills status`, `fabboard doctor .`) verts. |
| Vérifié | Conformité FabBoard, présence des licences et des documents M0, publication GitHub (`main` et `research/v2xx-protocol`), absence totale d’interaction contrôleur le 29 novembre 2026. |
| Non vérifié | Protocole V2xx, énumération USB macOS, cotes et câblage exacts de la ShopBot PRS (~2011), compatibilité réelle, mouvements, broche, reprise et performances. Aucun essai machine réalisé. |
| Autorité matérielle | `LEVEL 0 — OFFLINE ONLY` (voir [docs/SAFETY.md](docs/SAFETY.md)) : aucune commande envoyée au contrôleur. |

## Points ouverts

- Vérifier les droits de redistribution des deux images de style sous `.agents/skills/fab-technical-diagram/assets/` si souhaité sur le dépôt public.
- Les 18 éléments aval (`M3.2`, `M4.1`, `M6`, `M7`, `M8`, `M10`, `M11`, `M9`–`M9A`, `M12`–`M17`) seront spécifiés après les preuves protocole de `M2`–`M4.2`.
- Tauri v2 et Svelte 5 restent à valider techniquement vis-à-vis de l’isolation démon/UI (`R-022`, `R-027`, `R-011`).

## À suivre

- Élément à tester : [R-001 — M0](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md). Actions en attente : `A-003` et `A-004` dans [roadmap/actions/](roadmap/actions/).
