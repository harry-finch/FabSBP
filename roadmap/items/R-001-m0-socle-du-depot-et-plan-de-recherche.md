---
id: R-001
titre: "M0 — Socle du dépôt et plan de recherche"
resume: "Préparer le dépôt, la documentation, les frontières d’architecture et le plan de recherche, exclusivement hors ligne."
statut: livree
jalon: M0
cree: 2026-11-29
maj: 2026-11-29
livree: 2026-11-29
---
## But

Poser un socle documentaire, architectural et Git propre, doublement licencié et publié sur GitHub avant toute investigation sur la machine. L’utilisateur et les agents disposent ainsi d’un référentiel unique sur les cinq domaines d’état, le verrou de sécurité de niveau 0 et le protocole de recherche V2xx, sans risque de solliciter prématurément le contrôleur.

## Inclus

- Double licence open-source `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`) et mise à jour de la section Licence dans `README.md`.
- Intégration propre de la branche locale `fabboard/mise-d-equerre` dans `main`, création ou rattachement du dépôt GitHub public `FabSBP` (`origin`), puis création et publication de `main` et de la branche de travail `research/v2xx-protocol`.
- Création du journal chronologique `DEVLOG.md` à la racine, en conservant `ROADMAP.md` et `STATUS.md` uniquement à la racine (sans doublon sous `docs/`).
- Rédaction de `docs/ARCHITECTURE.md` posant les frontières conceptuelles : séparation démon/interface, 5 états (`ProgramState`, `ControllerState`, `MachineState`, `JobSetupState`, `ExecutionState`), `MachineProfile`, périmètre strict de pilotage machine (exécution directe de fichiers `.sbp` standard, hors FAO) et distinction origine XY / référence Z.
- Rédaction de `docs/SAFETY.md` (autorité matérielle `LEVEL 0 — OFFLINE ONLY`, coexistence non destructive avec le PC Windows SB3, portes de passage aux niveaux 1 à 8) et de `docs/TESTING.md` (stratégie de validation hors ligne, sur faux contrôleur, puis supervisée depuis macOS).
- Rédaction du plan et de la grille d’inventaire dans `docs/protocol/RESEARCH_PLAN.md` et mise en place des répertoires d’accueil (`docs/hardware/`, `docs/adr/`, `docs/recovery/`).

## Hors périmètre

- Tout code applicatif Rust ou TypeScript, manifeste `Cargo.toml` ou `package.json` (prévus en `R-022` pour Rust et `R-011` pour l’interface).
- Toute inspection du PC Windows SB3, branchement USB au contrôleur ShopBot ou capture de communication (`R-002` et `R-003`).
- Tout figeage prématuré des formats détaillés de `MachineProfile` ou du journal de reprise.

## Dépendances

- Aucune (`gh` authentifié sur le poste local pour la création et la publication initiale autorisées au jalon `M0`).

## Critères d'acceptation

- Le dépôt public `FabSBP` existe sur GitHub avec les branches `main` et `research/v2xx-protocol` poussées et un arbre de travail local propre.
- `LICENSE-MIT`, `LICENSE-APACHE`, `DEVLOG.md`, `docs/ARCHITECTURE.md`, `docs/SAFETY.md`, `docs/TESTING.md` et `docs/protocol/RESEARCH_PLAN.md` sont présents, cohérents entre eux et sans doublon de `STATUS.md` ni `ROADMAP.md` sous `docs/`.
- Les skills locales sous `.agents/skills/` (dont `controller-ux-ui`, `fab-design-system`, `ux-modern-expert`, `fab-technical-diagram`, `svelte-core-bestpractices`, `tauri-v2` et `web-design-guidelines`) ainsi que `skills-lock.json` sont présentes et cohérentes.
- `STATUS.md` atteste le niveau d’autorité matérielle 0 et l’absence totale de trafic envoyé au contrôleur.
- `fabboard roadmap lint` et `fabboard doctor .` ne signalent aucune erreur.

## Vérifications de l'utilisateur

- Examiner le dépôt GitHub public `FabSBP`, ses branches `main` et `research/v2xx-protocol` et l’affichage de la double licence `MIT OR Apache-2.0`.
- Relire et valider `docs/ARCHITECTURE.md`, `docs/SAFETY.md` et `docs/protocol/RESEARCH_PLAN.md` avant d’autoriser le démarrage de `M1`.
