---
id: R-041
titre: "Confirmer le palpage Z et le départ du programme"
resume: "Vérifier la cale, la pince et la surface sous la fraise avant de palper. Confirmer les protections et l’accès à l’arrêt d’urgence avant chaque nouveau départ."
statut: a-tester
cree: 2026-12-04
maj: 2026-12-06
livree:
---

## But

Éviter les erreurs de geste irréversibles au poste de conduite : palper Z sur la mauvaise surface (brut vs plateau/martyr) ou lancer un programme sans les équipements de protection et sans accès immédiat à l’arrêt d’urgence.

## Inclus

- Dissociation entre la surface sélectionnée pour la prochaine prise de référence (`selectedZSurface`) et la surface `Z0` réellement établie (`establishedZSurface`) : seules les actions explicites *Z0 manuel* et *Palper Z* modifient la référence active.
- Fenêtre de confirmation avant le palpage Z motorisé : confirmation de la cale et de la pince crocodile, choix explicite de la surface observée sous la fraise (bloquant en cas d’écart avec la cible) et vérification par rapport à la surface attendue par le programme (bloquant hors `LEVEL 6`, avertissement + rappel *Z0 manuel* en essai à vide déverrouillé).
- Fenêtre de confirmation avant chaque nouveau départ (simulation ou essai à vide) : rappel du fichier et du mode, deux cases initialement décochées (lunettes + casque antibruit, arrêt d’urgence à portée de main), plus une troisième case obligatoire en mode machine réelle confirmant la position de la clé de sécurité broche (`OFF` en essai à vide `LEVEL 6`, le contrôleur V2xx ne remontant pas cet état matériel ; préparée pour `ON` en usinage réel).
- Bouton manuel **Broche** à côté d’**Aspiration** avec fenêtre de confirmation à l’allumage (zone broche dégagée / pince serrée sans clé ni platine Z, lunettes + casque antibruit, arrêt d’urgence à portée) et coupure immédiate sans confirmation ; strictement verrouillé en mode machine réelle tant que `M15` (`LEVEL 7`) n’est pas qualifié.
- Invalidation automatique de la fenêtre ouverte en cas d’annulation, d’`Échap`, de `Stop` ou de changement du contexte machine (position, fichier, profil, `IN4`, mode), tout en gardant `Pause` et `Stop` immédiats et une reprise depuis pause confirmée sans modale supplémentaire.

## Hors périmètre

- Ajout d’une modale sur `Pause`, `Stop`, le jog continu ou une reprise ordinaire depuis une pause confirmée.
- Modification du protocole V2xx ou élargissement du niveau d’autorité matérielle.

## Dépendances

- `R-039`, `R-040` (ergonomie du poste de conduite et guidage des blocages).

## Critères d’acceptation

- Cliquer sur *Dessus du brut* ou *Plateau / martyr* ne modifie pas la référence `Z0` déjà établie tant que *Z0 manuel* ou *Palper Z* n’a pas été confirmé.
- Aucune commande de palpage ou de départ n’est envoyée au démon avant validation explicite des cases requises, et les tests hors ligne `ui/tests/cockpit.test.mjs` couvrent annulation, double clic, incohérence de surface et invalidation de contexte.
- Les raccourcis clavier de conduite sont neutralisés pendant l’affichage de la modale, et le bouton `Stop` reste immédiatement accessible dès qu’il est pertinent.

## Vérifications de l’utilisateur

La vérification opérateur se fait dans le simulateur via l’action [A-032](../actions/A-032-essayer-les-confirmations-de-palpage-et-de.md). [Parcours et conditions de confirmation](../../docs/UX_ARCHITECTURE.md).
