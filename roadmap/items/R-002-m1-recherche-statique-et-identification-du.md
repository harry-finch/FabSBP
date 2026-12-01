---
id: R-002
titre: "M1 — Recherche statique, matériel et corpus OpenSBP atelier"
resume: "Identifier le contrôleur, le poste Windows SB3 et l’énumération USB macOS, et collecter un corpus réel de fichiers .sbp et configurations sans envoyer de commande."
statut: livree
jalon: M1
cree: 2026-11-29
maj: 2026-12-01
livree: 2026-12-01
---
## But

Identifier avec exactitude le contrôleur V2xx de la ShopBot PRS (~2011), son poste Windows SB3 de référence, son énumération USB passive sur macOS et les fichiers OpenSBP réellement exécutés à l’atelier, sans envoyer la moindre commande active à la machine. Ce relevé factuel alimente à la fois l’observation du protocole (`M2`–`M4`) et les travaux hors ligne sur OpenSBP (`M5`) et le profil machine (`M7A`).

## Inclus

- Relevé matériel et visuel (hors tension ou sans sollicitation logicielle) consigné dans `docs/hardware/SHOPBOT_2011.md` : modèle et révision de la carte contrôleur, marquages visibles, câblage des fins de course/capteurs de proximité, platine Z, commande de broche et sorties accessoires.
- Relevé statique non intrusif du PC Windows dédié à SB3 : version de Windows et de SB3, identifiants USB (`VID`/`PID`), type et version du pilote (`FTD2XX` ou port COM virtuel), paramètres `.sbc`/`.ini` et macros locales (`C2`, `C3`, `C6`, `C7`, etc.).
- Relevé d’énumération USB passive sur le Mac de test (`system_profiler SPUSBDataType` / `ioreg`) au simple branchement du câble, sans ouvrir de port série ou d’interface USB ni émettre d’octet, suivi du rebranchement immédiat sur le PC Windows SB3.
- Synthèse documentaire et statique dans `docs/protocol/V2XX_RESEARCH.md` (sources publiques ShopBot/FabMo et composants hôtes inspectables légalement), chaque constat étant qualifié `CONFIRMED`, `STRONGLY_INFERRED`, `HYPOTHESIS` ou `UNKNOWN`, avec la liste priorisée des questions pour `M2`.
- Collecte et archivage sous `tests/fixtures/sbp/` d’un corpus représentatif de fichiers `.sbp` réels de l’atelier (nettoyés de toute donnée sensible), accompagné d’une fiche d’inventaire des commandes rencontrées.

## Hors périmètre

- Toute ouverture d’un port série ou d’un canal USB par un programme/terminal tiers et toute requête active de statut ou de version firmware (`R-005` en `M4.1`).
- Toute capture en direct du trafic entre SB3 et le contrôleur (`R-003` en `M2`).
- Tout mouvement d’axe ou changement d’état de sortie, ainsi que tout ajout de binaires ou bibliothèques propriétaires ShopBot dans le dépôt Git.

## Dépendances

- `R-001` (`M0`) livré et accord explicite de passage à `M1`.
- Accès au poste Windows SB3, à l’armoire contrôleur et au Mac portable à l’atelier.

## Critères d'acceptation

- `docs/hardware/SHOPBOT_2011.md` et `docs/protocol/V2XX_RESEARCH.md` documentent les identifiants `VID`/`PID`, le pilote Windows, la visibilité USB passive sur macOS et la liste explicite des inconnues protocolaires.
- Toutes les affirmations techniques portent leur source et leur niveau de preuve (`CONFIRMED` à `UNKNOWN`).
- Au moins 3 fichiers `.sbp` représentatifs de l’atelier sont versionnés sous `tests/fixtures/sbp/` avec leurs usages décrits, et `.gitignore` bloque tout fichier exécutable/binaire propriétaire.
- Le PC Windows SB3 est rebranché et vérifié dans son état nominal ; l’autorité matérielle demeure au niveau 0.

## Vérifications de l'utilisateur

- Réaliser ou transmettre les relevés visuels de l’armoire, les informations statiques du PC Windows SB3, la trace d’énumération USB passive sur le Mac et un jeu de fichiers `.sbp` réels de l’atelier.
- Confirmer que SB3 démarre et voit normalement la machine sur le PC Windows après rebranchement, puis valider les documents `M1` avant de passer à `M2`.
