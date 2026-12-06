---
id: A-033
type: tester
titre: "Exécuter la campagne M14 de reprise en l’air (5 scénarios) sur la ShopBot"
element: R-018
statut: a-faire
cree: 2026-12-06
par: agent
fait:
---

Suivre [docs/protocol/TEST_PROTOCOL_M14.md](../../docs/protocol/TEST_PROTOCOL_M14.md) en `LEVEL 6` (broche `OFF`, clé broche `OFF`, sans fraise, `OUT == 0x00`) pour valider les 5 scénarios d’interruption et de reprise :
1. Redémarrage de l’interface UI seule pendant le trajet.
2. Pause volontaire sans jog + modification `Feed override` + reprise exacte (`±0 pas`).
3. Pause volontaire + jog pas-à-pas + verrouillage reprise directe + « Préparer la ré-entrée (SafeZ → XY) » + reprise.
4. Débranchement USB volontaire + reconnexion + re-homing XY / X0-Y0 / Z0 + reprise guidée (`SafeZ → XY → Z`, sans rejouer `C2`/`C3`/`C9`).
5. Redémarrage démon avec `.sbp` ou contour modifié → affichage explicite `Reprise refusée` sans contournement, puis `Ignorer ce journal`.

Relever aussi le délai d’arrêt jog continu, la distance d’arrêt Z, les positions `ST50` finales et le retour nominal sous Windows SB3.
