# Corpus de fichiers OpenSBP (`.sbp`)

## 1. Jeux synthétiques de référence (`synthetic/`)

Créés pour les tests déterministes hors ligne de `M5` ([R-006](../../../roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md)) ; ils ne remplacent pas le corpus réel de l’atelier.

| Fichier | Couverture |
| --- | --- |
| [synthetic/01-contour-metrique.sbp](synthetic/01-contour-metrique.sbp) | Unités mm (`VD`), absolu (`SA`), variables `&var`, `MS`/`JS`, broche (`TR`, `C6`, `C7`), arc (`CG`), `PAUSE` message, `JH`, `END` |
| [synthetic/02-poche-pouces-relatif.sbp](synthetic/02-poche-pouces-relatif.sbp) | Unités pouces (`VD`), mode relatif (`SR`), appels structurés `C3`/`C2`, sorties numériques `SO` |

## 2. Corpus réel de l’atelier (en attente de `M1` / `A-005`)

| Fichier | Origine / Post-processeur | Particularités couvertes | État |
| --- | --- | --- | --- |
| *(à déposer après collecte M1)* | — | Découpe simple, poche, arcs `CG`, pauses `PAUSE`, appels `C*`, variables `&var` | En attente (`A-005`) |

Ne jamais déposer ici de binaires propriétaires ShopBot ni de fichiers contenant des données confidentielles.
