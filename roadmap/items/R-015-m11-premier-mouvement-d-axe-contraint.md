---
id: R-015
titre: "M11 — Premier mouvement d’axe contraint via CLI supervisé"
resume: "Réaliser depuis macOS les premiers mouvements FabSBP lents et bornés (1 à 5 mm max à <= 10 mm/s) séparément sur X, Y et Z, avec mesure physique et test d’arrêt contrôlé."
statut: livree
jalon: M11
cree: 2026-11-29
maj: 2026-12-03
livree: 2026-12-03
---
## But

Valider en conditions réelles ultra-encadrées la génération de flux de pas V2xx par FabSBP depuis macOS avant d’investir dans l’interface bureau complète : prouver le sens, la précision mécanique (`72,183661 pas/mm` en XY et `90,229567 pas/mm` en Z), la correspondance exacte entre `ACK6`/`ST50` et déplacement physique, ainsi que l’arrêt contrôlé propre sur les trois axes X, Y et Z testés séparément.

## Inclus

- Commande CLI supervisée `LEVEL 4 — CONSTRAINED MOTION` (`--live-constrained-motion`) imposant en dur des bornes infranchissables : un seul axe par commande (`X`, `Y` ou `Z`), distance absolue `<= 5,0 mm` (paliers recommandés `1,0 mm` puis `5,0 mm`), vitesse `<= 10,0 mm/s` (`600 mm/min`), et confirmation interactive explicite avant chaque départ.
- Séquence d’essai séparée sur les 3 axes en zone dégagée (broche `OFF`, sans fraise, arrêt d’urgence sous la main) :
  1. Axe `X` (`+1 mm`, `-1 mm`, `+5 mm`, `-5 mm`),
  2. Axe `Y` (`+1 mm`, `-1 mm`, `+5 mm`, `-5 mm`),
  3. Axe `Z` (**montée `+Z` en premier**, puis retour `-Z` dans l’air loin du plateau).
- Test d’arrêt contrôlé volontaire en cours de trajet (rampe de décélération propre close par `0x78`), vérifiant l’arrêt immédiat et la cohérence exacte de la position finale `ST50`.
- Enregistrement systématique dans le journal durable (`fabsbp-journal`) de chaque essai (blocs envoyés, `ACK6`, `ST50` avant/après, écart en pas).
- Protocole d’essai atelier pas-à-pas `docs/protocol/TEST_PROTOCOL_M11.md` avec tableau de relevé des mesures au réglet/pied à coulisse.

## Hors périmètre

- Tout mouvement multi-axe simultané, arc `CG`, déplacement rapide (`> 10 mm/s`) ou course `> 5 mm`.
- Tout référencement automatique (`C3`), palpage Z (`C2`) ou exécution de fichier `.sbp` complet (réservés à `M12.2` / `M13`).
- Toute activation de sortie `0xF0` ou broche (interdite par construction en `M11`).

## Dépendances

- `R-014` (`M10` validé en atelier avec retour nominal SB3) et `R-010` (`M8` livré).

## Critères d'acceptation

- Toute tentative de dépasser `5,0 mm`, `10,0 mm/s`, ou de combiner deux axes est refusée par le code avant l’émission du premier octet ; `OUT` reste strictement `0x00`.
- Sur chacun des 3 axes `X`, `Y` et `Z`, le sens physique correspond à l’axe/signe demandé, la distance mesurée au pied à coulisse correspond à `5,0 mm` (à la tolérance mécanique près), et `ST50` confirme le nombre exact de pas exécutés (`±0 pas`).
- L’arrêt contrôlé en cours de mouvement s’arrête proprement sans à-coup ni erreur de checksum, avec position `ST50` stationnaire et retour nominal confirmé sur Windows SB3.

## Vérifications de l'utilisateur

- Exécuter à l’atelier `docs/protocol/TEST_PROTOCOL_M11.md` sur X, Y et Z séparément (broche coupée, sans fraise), relever sens et distance mesurée sur chaque axe, valider l’arrêt contrôlé et confirmer le retour nominal SB3.
