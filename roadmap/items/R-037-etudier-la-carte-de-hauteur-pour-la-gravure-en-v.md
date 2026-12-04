---
id: R-037
titre: "Étudier la carte de hauteur pour la gravure en V"
resume: "Évaluer hors ligne l’effet d’un défaut de planéité sur une gravure de surface, puis décider sur mesures si une compensation Z mérite une qualification atelier."
statut: specifiee
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

Une feuille légèrement voilée peut donner à un même trait gravé en V plusieurs largeurs. L’étude doit établir si une carte de hauteur apporte un gain suffisant au regard d’un bon bridage ou du surfaçage du martyr.

## Inclus

- Associer une grille de hauteurs, d’abord synthétique ou relevée indépendamment, au brut, à sa fixation et aux références XY/Z. Afficher l’étendue mesurée, les échantillons manquants et l’amplitude de la correction simulée.
- Simuler sur un plan dérivé, explicitement activé pour la gravure de surface, l’interpolation Z des seuls traits concernés. Contrôler les dégagements et l’enveloppe sur l’ensemble de la trajectoire dérivée, transitions comprises.
- Établir la faisabilité d’un relevé adapté au matériau. La platine mobile de 3,2 mm documente un Z0 ponctuel. Un balayage automatique d’une surface en bois demande un moyen de mesure qualifié pour cet usage.

## Hors périmètre

- Acquisition automatique sur la machine et application d’une correction pendant la coupe dans cette étude. Les poches dimensionnelles, détourages traversants, rapides et mouvements de sécurité restent hors de la correction proposée.

## Dépendances

- R-026 pour les références et le palpage ponctuel. R-036 fournit une méthode de comparaison sur pièce si une qualification matérielle est décidée ultérieurement. [Profil atelier](../../profiles/shopbot-prs-atelier.toml) · [Fonction de nivellement de bCNC](https://github.com/vlachoudis/bCNC)

## Critères d'acceptation

- Une grille plane produit une correction nulle relativement au Z0 commun. Une grille inclinée de pente connue reproduit la variation attendue aux points intermédiaires dans la précision de représentation déclarée.
- La simulation signale une zone non couverte, un échantillon manquant nécessaire, une limite de correction dépassée ou un dégagement insuffisant. Un changement de bridage ou de repère invalide la carte. Le fichier SBP d’origine garde la même empreinte.
- Le bilan indique le moyen de relevé requis, la répétabilité à atteindre par rapport à la profondeur visée et comment comparer les largeurs de trait avec et sans carte. Il conclut à poursuivre l’essai ou à classer la piste.

## Vérifications de l'utilisateur

- Examiner la variation de largeur sur une gravure représentative et décider si elle justifie un essai atelier dédié.
