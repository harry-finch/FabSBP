---
id: R-027
titre: "M7B — Maquette interactive UX/UI et validation des parcours"
resume: "Choisir la disposition parmi 2 variantes puis valider dans le navigateur une maquette Svelte 5 interactive des parcours clés avant de coder M8 et M9."
statut: livree
jalon: M7B
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Concevoir, manipuler dans le navigateur et faire valider par l’utilisateur l’ergonomie complète de FabSBP sur la base des vraies capacités V2xx établies en `M4.2` et du profil `M7A`, avant d’écrire le moteur d’exécution `M8` et l’intégration bureau `M9`. Cette maquette garantit un poste de conduite agréable, calme et sûr, tout en fixant avec précision les états que le démon Rust devra exposer.

## Inclus

- Diagnostic préalable des frictions cognitives (`ux-modern-expert`) suivi de **2 variantes d’agencement du poste de conduite** (équilibre entre aperçu trajectoire, coordonnées Machine/Travail, zone isolée `Pause / Stop` et préparation guidée), soumises au choix de l’utilisateur avant réalisation complète.
- Maquette interactive cliquable en `Svelte 5 (runes) + Vite + TypeScript` sous `ui/`, bâtie sur le kit `fab-design-system` (liseré `#38BDF8` de 2 px, thèmes sombre et clair, i18n FR/EN, `tabular-nums`, icônes Lucide) et appliquant tous les garde-fous de `controller-ux-ui` (cibles `Pause`/`Stop` >= 36–40 px sans confirmation, démarrage armé, sécurité clavier/`window.blur`, saisies numériques à validation explicite).
- Barre de **simulation de scénarios** (clairement marquée comme mode maquette hors machine) permettant de basculer en un clic entre 7 situations réalistes strictement bornées aux capacités prouvées en `M4.2` : (1) état vide avant ouverture `.sbp` (`fab-illustration-system`), (2) assistant initial du `MachineProfile`, (3) préparation guidée séparant référencement XY, origine XY et référence Z, (4) usinage nominal (distinguant position mesurée vs estimée selon `M4.2`), (5) pause confirmée et déplacement manuel, (6) reprise guidée après incident, (7) alarme/défaut bloquant.
- Schémas techniques vectoriels intégrés (`fab-technical-diagram`, adaptés aux thèmes sombre et clair) illustrant sans ambiguïté : axes X/Y/Z du portique, origine XY (coin du brut vs butée fixe), référence Z (dessus du brut vs martyr) et mise en place de la platine Z.
- Déclaration de la cible locale `[[test]]` (`npm run dev`) dans `roadmap/projet.toml` pour ouvrir la maquette depuis FabBoard, et synthèse des contrats d’états validés dans `docs/UX_ARCHITECTURE.md` à destination de `M8` et `M9`.

## Hors périmètre

- L’enveloppe bureau `Tauri v2` et la communication IPC réelle avec le démon Rust (`R-011` en `M9.1`).
- Toute connexion USB/série, tout appel au pilote V2xx et toute action matérielle (la maquette fonctionne uniquement sur états simulés en mémoire).
- Tout indicateur, curseur d’avance ou retour temps réel que l’arbitrage `R-023` (`M4.2`) aurait déclaré absent sur le contrôleur V2xx.

## Dépendances

- `R-023` (`M4.2` — capacités V2xx réelles), `R-006` (`M5` — `ExecutionPlan`), `R-007` (`M6` — `RecoveryPlan`), `R-008` (`M7` — chronologie/ETA) et `R-009` (`M7A` — `MachineProfile` et `JobSetupState`).

## Critères d'acceptation

- `npm run check` (`svelte-check` avec 0 erreur et 0 avertissement d’accessibilité) et `npm run build` réussissent dans `ui/`.
- Les 7 scénarios s’affichent sans défilement vertical global du poste de conduite à `1440×900` et `1280×800`, en thème sombre comme en thème clair, avec un contraste WCAG AA >= 4.5:1.
- Tous les raccourcis simulés sont neutralisés dès qu’un champ ou un dialogue a le focus, `Pause` et `Stop` restent accessibles en un clic sans modale de confirmation, et les valeurs numériques respectent `tabular-nums`.
- Aucune capacité écartée en `M4.2` n’apparaît comme disponible, et `docs/UX_ARCHITECTURE.md` documente les états validés pour `M8` et `M9`.

## Vérifications de l'utilisateur

- Choisir la disposition préférée parmi les 2 variantes d’agencement du poste de conduite présentées en ouverture du jalon.
- Essayer sur son Mac les 7 scénarios de la maquette interactive (`npm run dev`), juger l’agrément visuel, la clarté des schémas XY/Z, la lisibilité de la confiance machine et l’ergonomie des arrêts, puis valider la maquette avant d’engager `M8` et `M9`.
