---
id: R-036
titre: "Comparer la qualité des pièces FabSBP et SB3"
resume: "Réutiliser l’éprouvette M16, puis comparer en M17 les cotes, les marques et la durée sur au moins trois pièces par logiciel dans les mêmes conditions."
statut: specifiee
jalon: M17
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

L’atelier doit pouvoir attribuer un écart de qualité au logiciel avec un degré de confiance explicite. La comparaison couvre séparément la précision dimensionnelle, l’état de surface, la répétabilité et le temps de coupe sur la même ShopBot PRS.

## Inclus

- Réutiliser le carré de 40 × 40 mm, la géométrie circulaire, la profondeur de 2 à 3 mm et la pause/reprise de R-020. Pour la campagne répétée, ajouter un raccord tangent droite–arc et un court lettrage sur une version commune du fichier.
- Alterner FabSBP et SB3 sur la même machine, au moins trois pièces par logiciel. Consigner versions, empreinte du fichier, profil, réglages SB3 de rampe, avance, régime, fraise et usure, matière, bridage, origine Z et position sur le panneau. Garder les autres conditions comparables et documenter toute exception.
- Mesurer X/Y, diamètre suivant plusieurs orientations et profondeur. Photographier les mêmes zones sous lumière rasante et à la même échelle (angle, raccord, lettrage et reprise). Chronométrer entre deux événements définis à l’identique.

## Hors périmètre

- Classement universel des contrôleurs et attribution à FabSBP d’un écart compatible avec la dispersion de l’atelier.

## Dépendances

- R-020 conserve la première coupe supervisée. Les répétitions s’inscrivent dans R-021 après validation de M16 et selon l’autorité matérielle accordée. Le protocole et la fiche de relevé se préparent hors ligne.
- Le poste de référence est documenté sous [ShopBot 3.8.42](../../docs/hardware/SHOPBOT_2011.md). R-032 qualifie l’écriture du cercle choisi. R-033 à R-035 peuvent ensuite être évalués séparément avec ce protocole.

## Critères d'acceptation

- Le rapport conserve les mesures brutes de chaque pièce, les photos repérées, la résolution des instruments, l’ordre des essais et les écarts aux conditions prévues. Il donne l’erreur par rapport à la cote nominale et la dispersion par logiciel.
- Le bilan qualifie chaque résultat comme favorable, comparable dans la précision de mesure, défavorable ou indéterminé. Un résultat mixte ou une série interrompue est publié comme tel.
- Toute attribution à un réglage s’appuie sur une série où seul ce réglage varie. Si l’usure, le jeu, la flexion, le bridage ou la matière peuvent expliquer l’écart, consigner le facteur et la vérification à effectuer.

## Vérifications de l'utilisateur

- Conduire les séries autorisées, relever les cotes et annoter les marques visibles au même endroit sur chaque pièce.
