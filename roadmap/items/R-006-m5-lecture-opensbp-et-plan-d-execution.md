---
id: R-006
titre: "M5 — Lecture OpenSBP et plan d’exécution"
resume: "Transformer hors ligne des fichiers OpenSBP représentatifs en plans d’exécution déterministes et inspectables."
statut: livree
jalon: M5
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Transformer hors ligne les fichiers OpenSBP réels de l’atelier en un `ExecutionPlan` sémantique, déterministe et relié instruction par instruction au source, afin que la ligne courante ne soit jamais confondue avec l’état d’exécution. Ce compilateur frontal permet d’inspecter un programme avant tout mouvement, d’en estimer fidèlement la durée (`M7`) et de reconstruire l’état modal à n’importe quel événement pour préparer une reprise sûre (`M6`).

## Inclus

- Analyseur lexical et syntaxique OpenSBP insensible à la casse des commandes, prenant en charge commentaires (`'`), en-têtes de post-processeurs FAO, paramètres modaux omis, unités (`VD` pouces/mm) et modes absolu/relatif (`SA` / `SR`).
- Évaluateur déterministe des variables utilisateur (`&var`), affectations et expressions arithmétiques courantes utilisées dans les fichiers FAO et en-têtes d’atelier.
- Modélisation explicite de `ProgramState` (unités, mode de coordonnées, vitesses d’usinage et de déplacement `MS`/`JS`/`VS`, position logique XYZ, intentions broche/sorties) et génération d’événements typés (`LinearMove`, `RapidMove`, `ArcMove` `CG`, `SetSpeeds`, `SpindleIntent` `TR`/`C6`/`C7`, `OutputIntent` `SO`, `ProgrammedPause` `PAUSE`, `SetupHookIntent` `C2`/`C3`).
- Traduction explicite des appels standard `C2`, `C3`, `C6`, `C7` en intentions sémantiques contrôlées par le moteur de préparation et d’autorité matérielle, sans exécution aveugle de macro externe.
- Traçabilité bidirectionnelle (`SourceSpan` ligne/colonne ↔ identifiants d’événements `E000001…`), empreintes déterministes du source et du plan, et rapport d’erreurs refusant explicitement toute commande inconnue ou exclue.
- Sous-commande CLI hors ligne d’analyse et d’inspection affichant le résumé du plan, l’enveloppe géométrique XYZ parcourue, les intentions broche/pauses et les diagnostics sur le corpus `tests/fixtures/sbp/`.

## Hors périmètre

- Les sauts cycliques ou arbitraires (`GOTO` / `GOSUB` généraux), les saisies interactives libres (`INPUT`) et les branchements conditionnels sur capteurs temps réel (`ON INP(...) GOTO`), rejetés explicitement avec un code diagnostic dédié en `M5`.
- Toute exécution sur le faux contrôleur ou la machine réelle (`M8`, `M13`) et tout calcul cinématique des durées (`R-008` en `M7`).

## Dépendances

- `R-022` (`M3.1` — socle du workspace Rust) pour héberger la crate `sbp`, et le corpus réel de fichiers `.sbp` collecté en `R-002` (`M1`) pour valider la couverture atelier (le développement sur fixtures représentatives est réalisable hors ligne sans attendre `M4`).

## Critères d'acceptation

- Deux compilations successives d’un même fichier `.sbp` produisent strictement les mêmes événements et la même empreinte de plan.
- L’ensemble des fichiers FAO représentatifs du corpus `tests/fixtures/sbp/` compile en plans inspectables avec calcul exact des bornes XYZ et correspondance événement ↔ ligne source.
- Toute commande inconnue, erreur de syntaxe ou construction dynamique hors périmètre (`GOTO` libre, `ON INP`) échoue proprement avec numéro de ligne et raison explicite, sans jamais être ignorée silencieusement.
- Pour tout indice d’événement du plan, l’état logique `ProgramState` requis à son point d’entrée est reconstructible de façon déterministe et couvert par `cargo test`.

## Vérifications de l'utilisateur

- Examiner la sortie d’inspection CLI générée sur ses fichiers `.sbp` réels d’atelier et valider la justesse des bornes XYZ, des vitesses, des pauses et de la reconnaissance des appels `C2`/`C3`/`C6`/`C7`.
