# Corpus de fichiers OpenSBP (`.sbp`)

## 1. Corpus réel de l’atelier (`atelier/` — collecté en `M1` le 1er décembre 2026)

Fichiers réels générés par **VCarve / PartWorks** pour la ShopBot PRS Standard de l’atelier (aucune donnée personnelle) :

| Fichier | Lignes | Origine Z déclarée (`&PWZorigin`) | Particularités couvertes |
| --- | --- | --- | --- |
| [atelier/contour-1.sbp](atelier/contour-1.sbp) | 124 | `Material Surface` (dessus brut) | Garde unité `IF %(25)=0 THEN GOTO UNIT_ERROR`, `CN, 90`, `C9`, `TR,18000`, `C6`, `PAUSE 2`, passes `M3`/`J3`, `C7`, `END` |
| [atelier/tr9.sbp](atelier/tr9.sbp) | 2 976 | `Table Surface` (martyr) | Arcs `CG, ,X,Y,I,J,T,-1\|1` (drapeau `T` + direction en 7ᵉ argument), `Z > 0` au-dessus du martyr, `TR,13850` |
| [atelier/trophee.sbp](atelier/trophee.sbp) | 700 | `Material Surface` (dessus brut) | Poche et rampes 3D `M3`, `TR,14850`, passes profondes jusqu’à `Z = -19.2 mm` |

## 2. Jeux synthétiques de référence (`synthetic/`)

Conservés pour tester les cas complémentaires (pouces, mode relatif `SR`, sorties `SO`, hooks `C2`/`C3`) :

| Fichier | Couverture |
| --- | --- |
| [synthetic/01-contour-metrique.sbp](synthetic/01-contour-metrique.sbp) | Unités mm (`VD`), absolu (`SA`), variables `&var`, `MS`/`JS`, broche (`TR`, `C6`, `C7`), arc (`CG`), `PAUSE` message, `JH`, `END` |
| [synthetic/02-poche-pouces-relatif.sbp](synthetic/02-poche-pouces-relatif.sbp) | Unités pouces (`VD`), mode relatif (`SR`), appels structurés `C3`/`C2`, sorties numériques `SO` |
