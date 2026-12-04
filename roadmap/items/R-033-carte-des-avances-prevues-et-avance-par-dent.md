---
id: R-033
titre: "Carte des avances prévues et avance par dent"
resume: "Repérer avant la coupe où le plan V2xx ralentit et pourquoi. Calculer l’avance par dent indicative lorsque le régime et le nombre de dents sont renseignés."
statut: specifiee
cree: 2026-12-03
maj: 2026-12-03
livree:
---
## But

Avant d’usiner, l’opérateur doit pouvoir localiser un ralentissement et comparer cet endroit avec une marque observée sur la pièce. Une indication d’avance par dent lui permet aussi de vérifier la cohérence de ses réglages de coupe.

## Inclus

- Sur l’aperçu existant, afficher en mm/min l’avance programmée et l’avance locale prévue par la planification utilisée pour l’exécution. Indiquer le profil, le pourcentage d’avance et l’événement OpenSBP concernés.
- Identifier la cause effectivement connue du ralentissement (rampe, plafond d’axe, jonction, limite de chaînage ou arrêt programmé). Afficher « cause indéterminée » si la provenance est indisponible. Distinguer déplacements rapides et pauses des mouvements de coupe.
- Sur les mouvements de coupe, calculer l’avance par dent en mm/dent à partir de l’avance locale en mm/min, du régime en tr/min et du nombre de dents de la fraise. Indiquer la provenance du régime utilisé.

## Hors périmètre

- Réglage automatique des avances ou de la broche, estimation de l’effort de coupe et mesure de vitesse physique.

## Dépendances

- R-017 et R-024 pour la planification et l’aperçu. R-030 permet de réutiliser la vue 3D. Une éventuelle valeur de régime mesurée requiert une source qualifiée en atelier. [Guide ShopBot des avances et vitesses](https://shopbottools.com/wp-content/uploads/2024/01/FeedsandSpeeds.pdf#page=5)

## Critères d'acceptation

- Sur un témoin avec une droite, un angle, un petit arc et une pause, les événements affichés renvoient à leur ligne source et aux vitesses du plan de référence dans la précision d’affichage. Une valeur indisponible est signalée. Changer de profil ou de pourcentage invalide la prévision précédente.
- Sur une zone prévue à 2 400 mm/min, une fraise de deux dents à 12 000 tr/min donne 0,10 mm/dent. À 1 200 mm/min, elle donne 0,05 mm/dent. Un régime ou un nombre de dents absent, nul ou invalide laisse l’indication indisponible.
- L’opérateur peut lire la valeur et sa cause indépendamment des couleurs. Consulter la carte hors ligne ne commande aucun mouvement.

## Vérifications de l'utilisateur

- Repérer un ralentissement sur une trajectoire connue et retrouver son emplacement sur l’éprouvette comparative R-036.
