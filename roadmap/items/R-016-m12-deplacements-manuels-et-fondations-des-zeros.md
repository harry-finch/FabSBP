---
id: R-016
titre: "M12.1 — Déplacements manuels et pose manuelle des zéros XY/Z"
resume: "Ajouter le jogging manuel borné en vitesse, l’arrêt contrôlé et l’établissement explicite manuel de l’origine XY et de la référence Z."
statut: idee
jalon: M12
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Activer dans l’interface opérateur le déplacement manuel (jogging) multi-axes avec plafonds de vitesse issus du profil, arrêt contrôlé immédiat et retour de position/état.
- Permettre l’établissement explicite et supervisé par l’opérateur de l’origine XY et de la référence Z **manuelle** (cale/feuille), distinctes l’une de l’autre et conditionnées à une position fiable. Ne jamais émettre un zéro automatiquement au chargement d’un fichier.
- Niveau 5 (mouvement manuel) ; ni palpage Z motorisé (isolé dans `R-026`) ni exécution autonome de programme OpenSBP. Dépend de `R-015`, `R-024` et `R-012`.

## Source et état

Source : découpage de M12 approuvé le 29 novembre 2026 ([FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M12). Élément en statut `idee`.
