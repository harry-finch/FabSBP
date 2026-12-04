---
id: R-035
titre: "Anticipation des trajectoires et dynamique par axe"
resume: "Planifier l’avance selon les limites de chaque axe, la courbure et les mouvements à venir. Évaluer les rampes en S sur un défaut de vibration reproductible."
statut: specifiee
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

Une suite de petites cordes ou l’entrée tangente dans un arc peut provoquer une variation d’avance qui laisse une marque. Le but est de traverser ces jonctions régulièrement tout en respectant les limites connues de la ShopBot.

## Inclus

- Versionner dans le profil les limites de vitesse et d’accélération de X, Y et Z, avec unités et origine de chaque valeur. Prévoir un chemin de compatibilité pour les profils existants.
- Anticiper freinage et relance sur les segments à venir, y compris les liaisons tangentes droite–arc. Tenir compte de l’accélération normale v²/R, de sa projection sur les axes et des changements de direction. Préserver les arrêts imposés.
- Comparer le plan actuel et le candidat sur les mêmes géométries. Étudier une rampe en S, qui limite la variation d’accélération, seulement si les essais de référence montrent une vibration répétable à une transition.

## Hors périmètre

- Hausse automatique des plafonds atelier, réglage auto du contrôleur et compensation de jeu mécanique.

## Dépendances

- R-032 et R-034 définissent les références géométriques. R-033 permet d’expliquer les variations prévues. La comparaison physique exploite R-036 après autorisation des essais correspondants.
- Le chaînage actuel et sa constante d’accélération sont visibles dans [le planificateur V2xx](../../crates/fabsbp-protocol/src/live_dry_run.rs). [Réglages de rampe ShopBot VR](https://shopbottools.com/wp-content/uploads/2024/01/SBG00253150707CommandRefV3.pdf#page=41) · [Dynamique de trajectoire Beckhoff](https://infosys.beckhoff.com/content/1033/dynamic/15425540747.html)

## Critères d'acceptation

- Les traces simulées d’une diagonale XYZ, de deux rayons différents et d’une jonction droite–arc respectent les limites de vitesse et d’accélération de chaque axe dans la précision d’encodage documentée.
- Sur deux parcours colinéaires équivalents de 180 et 181 segments couvrant la même distance, aucune chute d’avance supplémentaire ne s’explique par la seule frontière du lot. Une pause ajoutée à cette frontière déclenche le freinage et l’arrêt à la position prévue.
- Le bilan donne l’avance minimale aux jonctions, la durée et l’écart au contour pour chaque plan. Une rampe en S éventuelle fait l’objet d’un essai séparé avec les autres réglages fixes.

## Vérifications de l'utilisateur

- Si un profil candidat passe les essais hors ligne, comparer la zone de transition repérée sur les pièces R-036 et documenter le gain, l’absence de gain ou la dégradation.
