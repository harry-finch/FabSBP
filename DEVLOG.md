# Journal de développement

Journal chronologique des étapes significatives de FabSBP (les faits vérifiés courants sont tenus à jour dans [STATUS.md](STATUS.md)).

## 2026-11-29 — M0 : socle du dépôt, documentation et plan de recherche

### Entrées

- Cadrage adopté : [FABSBP_MASTER_PROMPT_v1.2.md](FABSBP_MASTER_PROMPT_v1.2.md).
- Mise d’équerre FabBoard validée (`A-001`, `A-002`) et spécification validée de [R-001](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md).
- Contexte atelier fourni par l’utilisateur : ShopBot PRS (~2011) raccordée à un PC Windows dédié sous SB3 (très peu utilisée, toujours supervisée), essais initiaux FabSBP prévus depuis macOS ; broche VFD, capteurs de fin de course sur XY uniquement, platine de palpage Z et futur asservissement de l’aspiration des copeaux.

### Choix

- Double licence open-source retenue : `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`), dépôt GitHub public `harry-finch/FabSBP`.
- Feuille de route structurée en 26 éléments actifs sur 21 jalons (`R-013` / `M9B` écartés suite à l’arrêt du projet FAO externe) : porte de viabilité V2xx explicite (`M4.2` / `R-023`), maquette interactive UX/UI (`M7B` / `R-027`) avant le moteur `M8`, dé-risquage matériel supervisé via CLI (`M10`–`M11`) avant l’intégration bureau `M9`–`M9A`, et séparation de sécurité entre zéros manuels (`M12.1`) et référencement XY / palpage Z motorisé (`M12.2`).
- Pile UX/UI complète installée et hiérarchisée dans [AGENTS.md](AGENTS.md) et [controller-ux-ui](.agents/skills/controller-ux-ui/SKILL.md) : `controller-ux-ui` > `fab-design-system` > `ux-modern-expert` + `fab-technical-diagram` > `svelte-core-bestpractices` + `tauri-v2` + `web-design-guidelines`.
- Conservation stricte de `ROADMAP.md`, `STATUS.md` et `DEVLOG.md` à la racine sans doublon sous `docs/`.

### Vérification

- Contrôle de conformité documentaire et de feuille de route (`fabboard roadmap lint`, `fabboard skills status`, `fabboard doctor .`).
- Vérification Git/GitHub (`git status`, fusion de `fabboard/mise-d-equerre` dans `main`, création du dépôt public `FabSBP`, publication des branches `main` et `research/v2xx-protocol`).
- Autorité matérielle maintenue à `LEVEL 0 — OFFLINE ONLY` : aucun branchement ni échange avec le contrôleur ShopBot.

### Non fait

- Aucun code Rust ou TypeScript, aucun `Cargo.toml` ni `package.json` (prévus en `R-022` / `M3.1` et `R-027` / `M7B`).
- Aucune inspection du PC Windows SB3, aucune énumération USB macOS ni capture de trames (prévues en `M1` / `R-002` et `M2` / `R-003`).
