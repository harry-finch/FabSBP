---
id: R-023
titre: "M4.2 — Porte de viabilité V2xx et arbitrage d’architecture"
resume: "Évaluer sur preuves la faisabilité du contrôle direct V2xx (issues A/B/C/D) et le transport USB macOS avant de développer le moteur complet."
statut: livree
jalon: M4
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Trancher formellement, sur la base des preuves accumulées entre `M1` et `M4.1`, si le pilotage direct du contrôleur V2xx depuis macOS (et Windows) répond aux exigences de sécurité, de télémétrie et de reprise de FabSBP avant d’investir dans le moteur complet et l’interface. Cet arbitrage protège le projet contre l’acharnement sur un protocole fermé inadapté ou contre des promesses de reprise impossibles à tenir honnêtement.

## Inclus

- Bilan technique contradictoire dans `docs/protocol/V2XX_VIABILITY_ASSESSMENT.md` évaluant sur preuves : la stabilité d’accès USB en espace utilisateur sur macOS, la nature des commandes attendues par le V2xx (commandes de mouvement intelligibles vs flux bas niveau), la distinction entre trame acquittée et mouvement exécuté, la gestion de pause/maintien et la lecture des entrées/positions.
- Décision d’architecture dans `docs/adr/ADR-0002-strategie-controleur-v2xx.md` retenant l’une des quatre issues du cadrage :
  - `A` : contrôle direct V2xx validé avec visibilité suffisante pour la suite nominale ;
  - `B` : contrôle direct V2xx retenu avec visibilité d’exécution partielle (reprise automatique bornée, priorité assumée à la reprise guidée avec recouvrement) ;
  - `C` : protocole direct inadapté, réorientation vers un adaptateur pilotant SB3 ;
  - `D` : contrôle logiciel impraticable, étude d’un remplacement de carte contrôleur.
- Mise à jour de cohérence de `docs/ARCHITECTURE.md` et `docs/SAFETY.md`, ainsi que la liste précise d’impacts éventuels sur les éléments `R-007` à `R-021` si l’option `B`, `C` ou `D` est choisie.

## Hors périmètre

- Toute émission de commande d’écriture ou de mouvement vers le contrôleur (`R-014` et `R-015`).
- Toute réécriture automatique de la feuille de route sans validation préalable de l’ADR par l’utilisateur.

## Dépendances

- `R-003` (`M2`), `R-022` (`M3.1`), `R-004` (`M3.2`) et `R-005` (`M4.1`).

## Critères d'acceptation

- `docs/protocol/V2XX_VIABILITY_ASSESSMENT.md` évalue chaque exigence critique (`streaming`, `ACK vs exécuté`, `pause`, `position`, `entrées`, `transport macOS`) avec renvoi direct aux preuves de `M2`–`M4.1`.
- `docs/adr/ADR-0002-strategie-controleur-v2xx.md` choisit explicitement `A`, `B`, `C` ou `D` et fixe les garanties exactes que `RecoveryPlan` (`M6`) et l’interface (`M9`) auront le droit d’afficher à l’opérateur.
- L’autorité matérielle demeure au niveau 2 (`READ-ONLY LIVE`).

## Vérifications de l'utilisateur

- Examiner `docs/protocol/V2XX_VIABILITY_ASSESSMENT.md` et valider l’arbitrage `A`, `B`, `C` ou `D` consigné dans `ADR-0002` avant d’autoriser la poursuite vers les jalons `M6`–`M11`.
