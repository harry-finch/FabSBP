---
id: R-026
titre: "M12.2 — Référencement machine et palpage Z motorisé"
resume: "Qualifier séparément les fins de course et la platine Z, puis implémenter le référencement et le palpage Z supervisés."
statut: idee
jalon: M12
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Séparer les mouvements jusqu’à contact capteur des simples déplacements manuels : qualifier d’abord la lecture fiable, la polarité et la latence des capteurs de fin de course **XY uniquement** (pas de capteur d’origine haut sur Z sur cette ShopBot PRS) et de la platine de palpage Z.
- Implémenter sous supervision humaine le cycle de référencement machine XY (homing XY) et le cycle de palpage Z motorisé à vitesse d’approche réduite, avec arrêt immédiat sur anomalie d’entrée et mise à jour traçable de la confiance par axe dans `MachineState` et `JobSetupState`.
- Niveau 5 avec protocole de sécurité dédié par capteur ; aucune exécution autonome de tâche complète. Dépend de `R-005` (`M4.1`), `R-009` (`M7A`) et `R-016` (`M12.1`).

## Source et état

Source : découpage de sécurité de M12 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), sections 5B, 5C et M12). Élément en statut `idee`.
