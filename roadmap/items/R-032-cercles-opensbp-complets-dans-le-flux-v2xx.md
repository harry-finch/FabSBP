---
id: R-032
titre: "Cercles OpenSBP complets dans le flux V2xx"
resume: "Vérifier hors ligne le parcours réellement encodé pour un cercle CG complet, deux demi-arcs et un cercle en cordes avant de retenir le témoin de première coupe."
statut: specifiee
jalon: M16
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

Un cercle peut apparaître correctement dans l’aperçu et disparaître à l’encodage si son point final coïncide avec son point initial. L’opérateur doit pouvoir compter sur un contour complet avant de monter la fraise pour l’éprouvette M16.

## Inclus

- Suivre un même fichier depuis son interprétation OpenSBP jusqu’aux blocs de mouvement V2xx. Reconstruire hors ligne le trajet XY commandé à partir de ces blocs.
- Comparer trois écritures du même cercle de rayon 10 mm dans les deux sens de parcours. Utiliser un seul CG, deux demi-arcs CG et 60 cordes linéaires. Ajouter un déplacement linéaire nul et deux cercles successifs.
- Conserver le repérage des événements pour situer une interruption et le reste du parcours au cours du second cercle.

## Hors périmètre

- Coupe matière, réglage d’avance et qualification générale de la reprise machine. Le protocole atelier de reprise relève de R-018.

## Dépendances

- R-006 (géométrie interprétée) et R-017 (exécution à vide). Le témoin à 60 cordes figure au [compte rendu M13](../../docs/protocol/TEST_PROTOCOL_M13.md).
- Le cas complet existe déjà dans [le test de l’interpréteur](../../crates/fabsbp-sbp/src/lib.rs). Le retour anticipé sur deux positions identiques se trouve dans [l’encodeur d’arcs](../../crates/fabsbp-protocol/src/live_dry_run.rs).

## Critères d'acceptation

- Pour chaque écriture et chaque sens, le tracé décodé passe par les quatre quadrants dans l’ordre attendu et revient au point initial à un pas XY près. Les bornes et l’écart radial sont comparés au cercle en tenant compte du pas machine et de la flèche des cordes.
- Deux cercles successifs produisent deux tours distincts. Un déplacement linéaire nul produit zéro déplacement. Un flux vide pour un cercle de rayon 10 mm fait échouer le test, même si sa position finale est correcte.
- Une pause simulée au milieu du second tour puis une reprise depuis un état connu couvrent la portion restante une seule fois. La comparaison porte aussi sur le sens et l’angle parcouru.

## Vérifications de l'utilisateur

- Relire le tracé décodé du cercle choisi pour R-020 lors de la préparation de M16.
