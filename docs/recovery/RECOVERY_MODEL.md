# Modèle de journal durable et de reprise (`M6` / `R-007`)

> **Statut : implémenté et testé hors ligne dans `crates/fabsbp-journal` le 1er décembre 2026.**

## 1. Principe fondamental

Une reprise après interruption n’est **jamais** un simple « saut à la dernière ligne du `.sbp` ». FabSBP réconcilie quatre éléments indépendants avant de proposer un `RecoveryPlan` inspectable :

1. **Identité immuable du job (`JobIdentity`)** : empreinte SHA-256 du fichier `.sbp`, empreinte SHA-256 du `ExecutionPlan` compilé, version du compilateur OpenSBP, identifiant et révision du `MachineProfile`. Toute dérive **refuse** la reprise automatique (`JournalError::IdentityMismatch`).
2. **Dernier événement confirmé matériellement** : le journal distingue explicitement `EventBuffered` (`ACK6` file tampon) et `EventConfirmed` (`ST50` compteurs matériels `XYZ`/`tot` confirmés en `M2`). La reprise s’ancre toujours sur le dernier événement **confirmé**.
3. **État modal reconstruit (`ProgramState`)** : position, unités, vitesse coupe/rapide, broche et sorties reconstruites de façon déterministe depuis l’`ExecutionPlan` à l’indice de reprise.
4. **Confiance physique par domaine (`MachineState`)** et **classe d’incident (`FailureClass`)**.

## 2. Format du journal durable (`NDJSON` séquencé)

- Un fichier `<job_id>.ndjson` orienté ajout (`AppendJournal`), où chaque ligne est un `JournalEntry { seq, timestamp_ms, kind }` JSON complet.
- L’écriture est en `O(1)` sans verrou lourd afin de ne jamais ralentir le streaming des blocs `192 B` ; `sync_data()` est appelé à la création, sur chaque `Checkpoint`, `EventConfirmed` et transition de cycle (`PauseConfirmed`, `Aborted`, `JobCompleted`).
- **Résistance aux coupures brutales** : à la relecture (`load_journal`), une dernière ligne partiellement écrite est détectée (`truncated_trailing_line = true`) et ignorée proprement sans corrompre les jalons antérieurs, tout en dégradant automatiquement la reprise vers `GuidedRecovery`.

## 3. Classes d’incident et dégradation de sécurité

| Classe d’incident | `FastResume` possible ? | Vérifications opérateur exigées par défaut |
| --- | --- | --- |
| `UiCrashOnly` (démon & machine sains, aucun jog en pause) | **Oui** (si confiance XY/Z intacte) | Zone dégagée autour de la fraise |
| `DaemonCrash` / `HostUsbDisconnect` | Non (`GuidedRecovery`) | Fraise, brut immobile |
| `ControllerPowerLoss` / `EmergencyStopOrIntervention` | Non (`GuidedRecovery`) | Fraise, brut, **référencement XY (`IN2`/`IN3`)**, **revérification Z0** |
| `StockOrToolMoved` | Non (`GuidedRecovery`) | Fraise, brut, **revérification Z0** |

## 4. Garde-fous de non-rejeu

- Les hooks de préparation (`C2`, `C3`, `C9`) et les `PAUSE` déjà franchies ne sont **jamais** rejoués automatiquement.
- Tout `RecoveryPlan` synthétise une séquence de ré-entrée explicite (`VerifyAndRestoreModalState` → `RetractToSafeZ` → `PositionXyAtSafeZ` → `RestartSpindleAndWait` si broche active → `ControlledPlungeToEntryZ`) et **n’est jamais exécuté implicitement** sans confirmation opérateur.
