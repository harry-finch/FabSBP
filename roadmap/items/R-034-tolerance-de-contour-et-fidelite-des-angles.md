---
id: R-034
titre: "Tolérance de contour et fidélité des angles"
resume: "Exprimer en millimètres l’écart géométrique autorisé. Vérifier séparément la discrétisation des arcs et les raccordements entre segments."
statut: specifiee
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

Sur un emboîtement, un arrondi involontaire peut empêcher le montage. Sur une courbe de finition, un raccord continu peut réduire les marques. L’opérateur doit savoir quelles parties du contour le pilotage est autorisé à modifier et dans quelle limite.

## Inclus

- Conserver le comportement existant à l’ouverture des anciens projets. Proposer explicitement un passage par le sommet programmé et, sur les raccords admissibles, un lissage avec écart maximal exprimé en mm.
- Distinguer la flèche de discrétisation d’un arc, la géométrie d’une jonction et la vitesse autorisée à cette jonction. Contrôler aussi l’écart total du chemin encodé au tracé source, quantification machine comprise.
- Associer le mode et la tolérance au plan prévisualisé et journalisé. Préserver le fichier source et les points imposés par une pause, une opération outil ou un changement de référence.

## Hors périmètre

- Modification des parcours en FAO, compensation du diamètre outil et garantie de précision dimensionnelle de la pièce.

## Dépendances

- R-032 fournit le témoin d’arc. Les modes de trajectoire LinuxCNC et les réglages distincts de jonction et d’arc de Grbl servent de références. [LinuxCNC](https://linuxcnc.org/docs/stable/html/user/user-concepts.html) · [Grbl](https://github.com/gnea/grbl/blob/master/doc/markdown/settings.md) · [Haas G187](https://www.haascnc.com/content/dam/haascnc/en/service/manual/operator/english---mill-ngc---operator%27s-manual---2025.pdf#page=447)

## Critères d'acceptation

- Sur un angle droit, un petit cercle et une droite tangente à un arc, comparer le tracé encodé à la géométrie de référence, y compris entre deux échantillons. Le mode de passage exact rejoint chaque sommet à la résolution de l’axe.
- Tester au moins deux tolérances réalisables. Dans chaque cas, l’écart total maximal respecte la valeur demandée. Une valeur impossible à la résolution du profil ou incompatible avec l’enveloppe machine est signalée avant exécution.
- Une pause placée au sommet conserve sa position et l’arrêt. À fichier et profil identiques, le réglage historique reproduit la trajectoire de référence.

## Vérifications de l'utilisateur

- Examiner dans l’aperçu un angle fonctionnel et un raccord de finition, puis valider la lisibilité de l’écart annoncé.
