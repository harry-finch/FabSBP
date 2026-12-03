# Architecture de FabSBP

> **Statut : validé sur socle applicatif hors ligne (`M0`–`M3.2`, `M5`–`M9.4`, `M9A`) et connexion réelle macOS lecture seule (`M4.1`).** Les décisions structurantes sont consignées dans [ADR-0001](adr/ADR-0001-isolation-demon-et-ipc.md) (isolation démon ↔ UI sur socket Unix `0600`) et [ADR-0002](adr/ADR-0002-strategie-controleur-v2xx.md) (arbitrage `M4.2` — Issue A : pilotage direct V2xx via `nusb` CP210x espace utilisateur).

## 1. Périmètre et frontière produit

FabSBP est une application autonome de pilotage machine destinée à une **ShopBot PRS (~2011)** équipée de son contrôleur **V2xx**, exécutant directement des fichiers **OpenSBP (`.sbp`) standard** produits par n’importe quel post-processeur d’atelier.

- **Ce que FabSBP fait** : établir et suivre la confiance d’état physique de la machine, guider la préparation de tâche, compiler un `.sbp` en plan d’exécution inspectable, estimer les temps, piloter le contrôleur dans le respect de l’autorité matérielle, journaliser durablement l’exécution et proposer des plans de reprise sûrs.
- **Ce que FabSBP ne fait pas** : aucune fonction de FAO (pas de création de géométrie ni de génération de parcours d’outil), et aucune dépendance vers un logiciel de FAO particulier.

## 2. Séparation des sous-systèmes

L’interface opérateur n’est **jamais** la source de vérité de l’exécution machine. Un plantage ou une fermeture de l’interface graphique ne doit pas entraîner une perte de contrôle ni une corruption du suivi d’exécution.

```text
Interface opérateur (Tauri v2 + Svelte 5 — candidat à confirmer en M7B / M9.1)
        │  IPC local typé (ADR-0001 en M3.1)
        ▼
Démon de contrôle Rust (fabsbp-daemon / cœur sans dépendance UI)
  ├── fabsbp-core       5 domaines d’état, invariants de sécurité, machine à états
  ├── fabsbp-profile    MachineProfile TOML, JobSetupRequirements, règles d’invalidation
  ├── fabsbp-sbp        Parseur/interpréteur OpenSBP -> ExecutionPlan + SourceSpan
  ├── fabsbp-journal    Journal durable orienté ajout, checkpoints, RecoveryPlan
  ├── Estimateur temps  Durée planifiée, chronologie et ETA issus d’ExecutionPlan
  └── Moteur & Prévol   File, rétro-pression, pause confirmée, intervention manuelle
        │
        ▼
Pilote contrôleur (fabsbp-protocol / transport abstrait macOS, Windows, Linux)
        │
        ▼
Contrôleur ShopBot V2xx  (ou faux contrôleur déterministe en M3.2 / M8)
```

Le découpage exact des crates Cargo et le modèle d’isolation processus démon ↔ interface seront tranchés dans `ADR-0001` (`M3.1` / [R-022](../roadmap/items/R-022-m3-1-socle-du-workspace-rust-et-isolation-coeur.md)).

## 3. Les cinq domaines d’état (séparation stricte)

Les cinq états suivants ne doivent jamais être fusionnés dans une structure unique :

| Domaine | Rôle | Invariant clé |
| --- | --- | --- |
| `ProgramState` | État logique/modal issu de l’interprétation OpenSBP (unités, mode absolu/relatif, vitesses, variables `&var`, position logique, intentions broche/sorties). | Un `ProgramState` connu ne prouve jamais la position physique réelle. |
| `ControllerState` | Ce que le protocole V2xx rapporte réellement (connexion, micrologiciel, entrées/sorties, tampon, acquittements, position rapportée si disponible). | Aucun champ n’est présumé exister avant preuve en `M2`–`M4.1`. |
| `MachineState` | Ce que FabSBP peut **physiquement tenir pour fiable** (référencement **par axe**, origine XY fiable ou non, référence Z fiable ou non, outil et état broche confirmés ou inconnus). | Coupure d’alimentation, arrêt d’urgence ou mouvement non maîtrisé invalident la confiance physique même si le journal est intact. |
| `JobSetupState` | Adéquation entre les exigences de la tâche courante et l’état physique vérifié (`MachineState`), selon le `MachineProfile` actif. | Une case cochée dans l’interface ne peut jamais fabriquer une confiance physique absente. |
| `ExecutionState` | Avancement dans le plan compilé (`ExecutionPlan`), dernier événement envoyé / acquitté / confirmé (selon preuves protocole), pause, alarme et point de contrôle. | Ne jamais assimiler *acquitté* et *exécuté physiquement* sans preuve protocole. |

## 4. Pipeline OpenSBP, temps et reprise

Le numéro de ligne source n’est **jamais** l’état canonique d’exécution ni la base du calcul de progression :

```text
fichier.sbp -> Parseur -> Interpréteur (ProgramState) -> ExecutionPlan (événements E000001… + SourceSpan)
                                                            ├── Estimateur de temps & chronologie (M7)
                                                            ├── Moteur d’exécution & prévol (M8)
                                                            └── Journal durable & RecoveryPlan (M6)
```

- **Traçabilité** : chaque événement sémantique conserve son lien exact vers le source (`SourceSpan`).
- **Commandes inconnues ou exclues** : toute instruction non prise en charge ou dynamique hors périmètre (ex. `ON INP(...) GOTO`) est rejetée explicitement ; aucune commande susceptible d’affecter la machine n’est ignorée en silence.
- **Reprise (`RecoveryPlan`)** : la reprise reconstruit `ProgramState`, réconcilie `ControllerState` et `MachineState`, impose les vérifications humaines requises et produit un plan inspectable (dégagement Z sûr, repositionnement, recouvrement maîtrisé si pertinent) plutôt qu’un saut naïf à la dernière ligne. La précision réelle de la reprise automatique dépendra directement des preuves de `M2`–`M4.2` (`ADR-0002`).

## 5. `MachineProfile`, origines XY / Z et séquences structurées

`MachineProfile` est configuré une fois en TOML versionné, validé progressivement et réutilisé sur toutes les tâches (les dérogations ponctuelles par tâche ne modifient jamais le profil sur disque) :

1. **Capacités et limites physiques** : enveloppe XYZ, plafonds d’avance, caractéristiques de l’électrobroche VFD.
2. **Configuration d’atelier** :
   - référencement **par axe** — le contexte déclaré pour la ShopBot PRS de l’atelier comporte des **fins de course sur XY uniquement** (aucun capteur d’origine haut sur Z), à confirmer en `M1` ;
   - platine de palpage Z (`Z-zero plate`), électrobroche VFD, futur asservissement d’aspiration des copeaux sur entrée/sortie contrôleur, position de stationnement.
3. **Politique de préparation guidée et séquences avant/après tâche** : actions typées et structurées soumises à leur propre niveau d’autorité matérielle (aucun script OpenSBP brut actif par défaut).

**Séparation non négociable des références** :

- **Référencement machine (XY)** : établit le repère machine sur les axes dotés de capteurs physiques.
- **Origine travail XY** : point de référence pièce dans le plan horizontal (ex. coin du brut ou butée fixe).
- **Référence Z** : hauteur de référence verticale (ex. dessus du brut ou surface du martyr), établie manuellement (cale/feuille) ou par cycle dédié sur platine Z qualifié séparément (`M12.2`).

Cycle de vie du profil : `Draft` -> `Configured` -> `SoftwareValidated` -> `PhysicallyValidated` (interdit tant qu’un champ requis reste `placeholder` ou sans protocole matériel supervisé).

## 6. Pause interactive, télémétrie et interface opérateur

Une pause programmée ou demandée suit une machine à états explicite :

`RUNNING -> PAUSE_REQUESTED -> PAUSE_CONFIRMED -> [MANUAL_INTERVENTION] -> RESUME_PREPARATION -> RUNNING`

Si l’opérateur déplace la machine pendant une pause confirmée, la reprise directe est interdite tant que le contexte de reprise n’a pas été restauré et revalidé. Toute position interpolée depuis le plan est visuellement distinguée d’une mesure contrôleur réelle.

L’interface opérateur suit une pile de skills UX/UI strictement hiérarchisée (voir [AGENTS.md](../AGENTS.md) et [controller-ux-ui](../.agents/skills/controller-ux-ui/SKILL.md)) :

1. **Sécurité et vérité machine** (`controller-ux-ui`, `interactive-runtime-control`) ;
2. **Identité et jetons de la famille Fab** (`fab-design-system`, accent `#38BDF8`, `fab-illustration-system`) ;
3. **Clarté cognitive, assistants guidés et schémas XY/Z** (`ux-modern-expert`, `fab-technical-diagram`) ;
4. **Exécution technique** (`svelte-core-bestpractices`, `tauri-v2`, `web-design-guidelines`).

Une **maquette interactive Svelte 5** (`M7B` / [R-027](../roadmap/items/R-027-m7b-maquette-interactive-ux-ui-et-validation-des.md)) sera validée par l’utilisateur après la porte V2xx (`M4.2`) et **avant** l’écriture du moteur `M8` et de l’intégration bureau `M9`.
