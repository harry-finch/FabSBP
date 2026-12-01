---
id: R-018
titre: "M14 — Validation de la reprise sans usinage"
resume: "Éprouver en conditions réelles sans coupe tous les scénarios d’interruption, de perte de confiance et de reprise (rapide ou guidée) à partir du journal durable."
statut: specifiee
jalon: M14
cree: 2026-11-29
maj: 2026-12-01
livree:
---
## But

Prouver en conditions réelles — avant la moindre coupe dans la matière — que FabSBP sait récupérer proprement une tâche interrompue sans jamais risquer une collision ou un redémarrage aveugle : reprise rapide uniquement quand la confiance physique est intacte, reprise guidée avec re-référencement et séquence de ré-entrée dès que la confiance est dégradée, et refus net si le fichier `.sbp` ou le profil a changé.

## Inclus

- Campagne d’essais d’interruptions maîtrisées en l’air (`LEVEL 6`, broche `OFF`, sans fraise, `docs/protocol/TEST_PROTOCOL_M14.md`) couvrant :
  1. **Crash / redémarrage de l’interface UI seule** pendant la tâche (survie du démon + reconnexion transparente ou reprise rapide).
  2. **Pause volontaire sans jog** puis reprise directe exacte (`±0 pas`), en vérifiant le maintien ou la réinitialisation explicite du `Feed override`.
  3. **Pause volontaire + jog manuel** → verrouillage obligatoire de la reprise directe, séquence de ré-entrée (`SafeZ` → XY → plongée simulée) puis fin de parcours.
  4. **Débranchement USB volontaire en plein trajet** → détection immédiate, passage en défaut, dégradation de la confiance physique, reconnexion, puis **reprise guidée** imposant re-référencement XY + re-Z0 + checklist de reprise (`M6`).
  5. **Redémarrage du démon + journal périmé / fichier `.sbp` modifié / profil modifié** → refus explicite et lisible par l’opérateur avec explication de la cause exacte.
- Vérification de l’alignement physique en fin de reprise (position de reprise et position finale `ST50` vérifiées sans décalage).

## Hors périmètre

- Aucune activation de la broche ni aucune coupe réelle (`R-019`, `R-020`).
- Aucun test destructif provoquant un choc mécanique ou une coupure secteur brutale en pleine coupe.

## Dépendances

- `R-017` (`M13` exécution en l’air validée), `R-007` (`M6` journal et planificateur de reprise) et `R-026` (`M12.2`).

## Critères d'acceptation

- Chacun des 5 scénarios d’interruption produit exactement la classe de reprise attendue (`FastResumePossible`, `GuidedRecoveryRequired` ou `Refused`), sans aucun contournement possible dans l’UI.
- Après un débranchement USB ou un redémarrage complet du démon, la reprise guidée réconcilie la confiance physique (re-homing XY + Z0), exécute la ré-entrée en `SafeZ` sans jamais rejouer de hook `C2`/`C3`/`C9`, et termine le parcours exact en l’air.
- Toute modification d’un seul octet du `.sbp` ou du profil entre l’arrêt et la reprise entraîne un refus immédiat (SHA-256).

## Vérifications de l'utilisateur

- Exécuter à l’atelier en l’air (broche `OFF`, sans fraise) les 5 scénarios de `docs/protocol/TEST_PROTOCOL_M14.md` et valider que chaque écran de reprise est clair, impossible à mal utiliser et géométriquement exact.
