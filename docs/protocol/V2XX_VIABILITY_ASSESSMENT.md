# Bilan contradictoire de viabilité du contrôleur ShopBot V2xx (`M4.2` / `R-023`)

> **Date** : 3 décembre 2026  
> **Autorité matérielle** : `LEVEL 2 — READ-ONLY LIVE` (aucune écriture ni mouvement exécuté à ce stade)  
> **Sources primaires** : relevé `M1` ([SHOPBOT_2011.md](../hardware/SHOPBOT_2011.md)), captures passives `M2` ([V2XX_WIRE_FORMAT.md](V2XX_WIRE_FORMAT.md)), rejeu hors ligne `M3.2` (`fabsbp-protocol`), essai macOS lecture seule `M4.1` ([TEST_PROTOCOL_M4_1.md](TEST_PROTOCOL_M4_1.md), réalisé devant la machine le `2026-12-03`).

---

## 1. Synthèse de l’évaluation des 6 exigences critiques

| Exigence critique | Verdict | Niveau de preuve | Synthèse factuelle |
| --- | --- | --- | --- |
| **1. Transport USB espace utilisateur macOS** | **VIABLE** | `CONFIRMED` (`M4.1`) | Accès natif `nusb` (IOKit) vers les deux interfaces CP210x `0x10C4:0x83C4` (`V204ShopBot` `921 600 8N1` + `SpindleControl` `9 600 8N1`) **sans pilote noyau ni kext** : `103/103` sondages `PollStatus` + `3/3` `ReadIdentity64` + lecture Modbus `12 007 tr/min`, `0` erreur, anti-veille `caffeinate` actif, fermeture propre `IFC_ENABLE = 0` et retour nominal immédiat sous Windows SB3 vérifié par l’opérateur. |
| **2. Nature des commandes V2xx (flux de pas)** | **VIABLE** | `CONFIRMED` (`M2`, `M3.2`) | Le V2xx consomme des blocs de flux de pas structurés (`0xF9` taille `192 B` / `64 B`, opcodes `0x40` période d’horloge + `0x6x` vecteurs de pas signés + `0x74` condition d’arrêt matériel + `0x78` fin de bloc + checksum), décodés et encodés à `±0 pas` sur le corpus `M2` et les 3 fichiers VCarve atelier (dont `tr9.sbp`, 72 arcs). |
| **3. Distinction acquitté (`ACK6`) vs exécuté (`ST50`)** | **VIABLE** | `CONFIRMED` (`M2`) | Le contrôleur expose **explicitement** les deux états : `ACK6` (`6 B`) confirme l’entrée d’un bloc dans le tampon circulaire (`8` emplacements), tandis que `ST50` (`50 B`, octets `18..30` et `44..46`) rapporte les **compteurs matériels de pas réellement exécutés** `(X, Y, Z)` + total cumulatif `mod 65536`. FabSBP n’a pas à deviner si un bloc acquitté a été exécuté. |
| **4. Visibilité temps réel des positions** | **VIABLE** | `CONFIRMED` (`M2`, `M4.1`) | `ST50` retourne les 3 compteurs signés 32 bits `(X, Y, Z)` en pas (`72,183661 pas/mm` XY, `90,229567 pas/mm` Z) à chaque `0xE0`. Confirmé en mouvement dans `M2` et confirmé stable `(0, 0, 0)` à 4 Hz depuis macOS en `M4.1`. |
| **5. Lecture temps réel des entrées & sorties** | **VIABLE** | `CONFIRMED` (`M2`, `M4.1`) | `ST50[1]` (`IN_lo`) et `ST50[49]` (`OUT`) lus en direct à 4 Hz depuis macOS en `M4.1` : basculement réel confirmé sur **`IN1` platine Z** (`0x1F ↔ 0x0F`, masque `0x10`) et sur **`IN4` bouton rouge Stop** (`0x1F ↔ 0x9F`, masque `0x80`). `IN2`/`IN3` (fins de course X/Y NC, `0x20`/`0x40`) confirmés en `M2`. `IN5` reste non observé (`UNKNOWN`, aucun bouton bleu Reset sur le coffret). |
| **6. Pause, arrêt matériel et reprise** | **VIABLE (avec discipline)** | `CONFIRMED` (`M2`) / `STRONGLY_INFERRED` (rampe arrêt à qualifier en `M11`) | L’arrêt sur entrée (`0x74`) et l’arrêt d’urgence `IN4` interrompent le flux ; les compteurs matériels `ST50` permettent de réconcilier la position exacte au pas près. La rampe de décélération logicielle propre (`0x78`) et la réconciliation après interruption seront qualifiées physiquement en `M11` et `M14`. |

---

## 2. Points encore à qualifier en `M10`–`M15` (risques résiduels maîtrisés)

1. **Écritures non-mouvement (`M10` — `LEVEL 3`)** : confirmer sur matériel réel depuis macOS que `0xF9`, `0x81` (écriture + relecture + restauration exacte des compteurs) et `COM7` Modbus `FC 0x10` (consigne RPM broche coupée + restauration) fonctionnent sans effet de bord.
2. **Génération de pas réelle et arrêt contrôlé (`M11` — `LEVEL 4`)** : valider sens, précision (`1 mm` puis `5 mm` à `≤ 10 mm/s`), exactitude `±0 pas` sur `ST50` et rampe d’arrêt contrôlé sur X, Y et Z séparément.
3. **Homings XY et palpage Z motorisé (`M12.2` — `LEVEL 5`)** : qualifier les déclenchements `0x74` sur `IN2`, `IN3` et `IN1` (`3,2 mm`), puis la vitesse d’approche palpage Z (encore `placeholder`).
4. **Sorties numériques `0xF0` (`M15` — `LEVEL 7`)** : vérifier le rôle physique exact de `OUT4` (câblé avec `OUT1` dans `MTCon.sbp`) et attribuer la borne libre (`OUT5`–`OUT12`) de l’aspiration copeaux.
5. **Reprise après coupure d’alimentation / perte de pas** : le contrôleur étant en boucle ouverte (pas-à-pas sans codeur absolu), une coupure de puissance ou un déclenchement E-Stop invalide physiquement la position même si `ST50` existait avant l’incident — la **reprise guidée** avec re-référencement XY + vérification Z reste donc non négociable (`M6`, `M14`).

---

## 3. Comparaison contradictoire des 4 issues (`A` / `B` / `C` / `D`)

| Issue | Description | Évaluation sur preuves `M1`–`M4.1` |
| --- | --- | --- |
| **Issue A (Retenue)** | Pilotage direct V2xx validé avec visibilité suffisante pour la suite nominale | **Justifiée par les faits** : transport macOS `nusb` prouvé en direct (`M4.1`), séparation `ACK6` vs `ST50` prouvée (`M2`), compteurs `XYZ` matériels + entrées `IN1`/`IN4` vérifiés en direct (`M4.1`), `COM7` Modbus broche lu en direct (`M4.1`), retour SB3 intact. |
| **Issue B** | Pilotage direct avec visibilité d’exécution partielle | Pessimiste par rapport aux preuves : `ST50` expose bien les pas exécutés réels (`axis_steps` + `total_steps_mod65536`). FabSBP conserve malgré tout la priorité à la reprise guidée dès qu’une panne compromet la confiance physique (boucle ouverte). |
| **Issue C** | Abandon du protocole direct au profit d’un adaptateur SB3 | Inutile et moins fiable : imposerait de conserver un PC Windows 7 + SB3 en intermédiaire alors que macOS parle déjà nativement au V2xx et au variateur HSD sans pilote noyau. |
| **Issue D** | Remplacement matériel de la carte contrôleur | Hors sujet : la carte `P/N 00249` fw `222` et les deux ponts CP210x fonctionnent parfaitement. |

---

## 4. Recommandation

**Adopter l’Issue A** dans [ADR-0002-strategie-controleur-v2xx.md](../adr/ADR-0002-strategie-controleur-v2xx.md), tout en maintenant l’échelle graduée d’autorité (`M10` `LEVEL 3` → `M11` `LEVEL 4` → `M12` `LEVEL 5` → `M13`–`M17`) et la séparation stricte entre position rapportée par le contrôleur (`ControllerState`) et confiance physique réelle (`MachineState`).
