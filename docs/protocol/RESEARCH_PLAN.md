# Plan de recherche matérielle et protocole ShopBot V2xx

> **Autorité matérielle pendant `M0` et `M1` : `LEVEL 0 — OFFLINE ONLY`.**
> Ce document organise les relevés statiques de `M1` ([R-002](../../roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)) et prépare la campagne d’observation passive de `M2` ([R-003](../../roadmap/items/R-003-m2-observation-passive-des-communications.md)) en vue de l’arbitrage `M4.2` ([R-023](../../roadmap/items/R-023-m4-2-porte-de-viabilite-v2xx-et-arbitrage-d.md)).

## 1. Contexte déjà déclaré par l’utilisateur (à confirmer physiquement en `M1`)

| Point | Déclaration initiale | Niveau de preuve actuel |
| --- | --- | --- |
| Machine | ShopBot PRS Gantry (~2011) | `HYPOTHESIS` (à relever sur plaque/armoire) |
| Contrôleur | Carte ShopBot V2xx | `HYPOTHESIS` (modèle exact et révision à relever) |
| Poste actuel | PC Windows dédié sous SB3, peu utilisé et toujours supervisé | `CONFIRMED` (usage déclaré) |
| Poste d’essai FabSBP | Mac (macOS) dans un premier temps, avec retour immédiat sur Windows SB3 | `CONFIRMED` (stratégie retenue) |
| Broche | Électrobroche industrielle VFD | `HYPOTHESIS` (modèle VFD et mode de commande à relever) |
| Fins de course | Capteurs sur X et Y uniquement (aucun capteur haut sur Z) | `HYPOTHESIS` (numéros d’entrées et polarité à relever) |
| Palpage Z | Platine de palpage Z (`Z-zero plate`) câblée sur une entrée | `HYPOTHESIS` (numéro d’entrée et épaisseur exacte à relever) |
| Aspiration copeaux | Asservissement prévu prochainement sur entrée/sortie du contrôleur | `UNKNOWN` (câblage à venir) |

## 2. Grille d’inventaire pour `M1` (sans commande active)

Les constats seront consignés dans `docs/hardware/SHOPBOT_2011.md` et `docs/protocol/V2XX_RESEARCH.md`.

### 2.1 Armoire et matériel (visuel / hors tension)
- [ ] Modèle exact, révision PCB et marquages de la carte contrôleur V2xx.
- [ ] Référence de la puce USB/série si visible (ex. FTDI) et connectique d’interface.
- [ ] Modèle du variateur VFD, câblage marche/arrêt et éventuelle commande vitesse (analogique / Modbus / relais).
- [ ] Câblage des entrées numériques : fins de course X et Y, platine Z, bouton d’arrêt d’urgence (E-Stop), entrées libres pour l’aspiration.
- [ ] Épaisseur mesurée de la platine Z et course utile approximative XYZ de la table.

### 2.2 Poste Windows dédié SB3 (inspection statique non intrusive)
- [ ] Version de Windows et architecture (32/64 bits).
- [ ] Version exacte de ShopBot 3 (SB3) installée et mode contrôleur configuré.
- [ ] Identifiants USB dans le Gestionnaire de périphériques : `VID`, `PID`, chaîne fabricant/produit, numéro de série (si non sensible).
- [ ] Pilote installé : `FTD2XX` direct, port COM virtuel (`VCP`) ou autre ; nom et version des pilotes/DLL observés (ne jamais copier ni commiter d’exécutables ou DLL propriétaires).
- [ ] Fichiers de configuration SB3 (`.sbc`, `.ini`, table d’entrées/sorties, pas par mm, rampes/vitesses) et macros locales utilisées (`C2`, `C3`, `C6`, `C7`, etc.).

### 2.3 Énumération USB passive sur macOS (sans ouvrir de port)
- [ ] Brancher brièvement le câble USB du contrôleur sur le Mac (broche coupée, aucun programme série/USB ouvert) et relever uniquement les descripteurs OS via `system_profiler SPUSBDataType` et `ioreg -p IOUSB -l`.
- [ ] Vérifier si macOS crée ou non un périphérique `/dev/cu.usbserial-*` natif ou si un `VID/PID` personnalisé impose un accès USB en espace utilisateur (`rusb` / `libftdi`).
- [ ] Rebrancher immédiatement le câble sur le PC Windows et confirmer que SB3 reconnaît normalement le contrôleur.

### 2.4 Corpus réel OpenSBP et sources publiques
- [ ] Collecter au moins 3 fichiers `.sbp` représentatifs des usages réels de l’atelier (nettoyés de toute donnée personnelle) dans `tests/fixtures/sbp/`.
- [ ] Recenser les commandes OpenSBP et appels `C*` réellement présents dans ce corpus pour calibrer `M5` ([R-006](../../roadmap/items/R-006-m5-lecture-opensbp-et-plan-d-execution.md)).
- [ ] Inventorier la documentation publique ShopBot / OpenSBP / FabMo pertinente pour la génération V2xx (en distinguant strictement V2xx vs FabMo/TinyG/G2core).

## 3. Les 6 questions critiques à trancher en `M2`–`M4.1` (pour `M4.2` / `ADR-0002`)

L’observation passive sous Windows SB3 (`M2` / `R-003`) puis la lecture seule depuis macOS (`M4.1` / `R-005`) doivent répondre preuves à l’appui aux six questions suivantes :

1. **Couche transport & cadrage** : transferts USB bulk/control FTDI ou flux série virtuel ? Quels délimiteurs, séquences, checksums et contrôles de flux ? L’accès en espace utilisateur sur macOS est-il stable sans extension noyau ?
2. **Acquittement vs exécution physique (question prioritaire pour la reprise)** : l’hôte peut-il distinguer une commande *reçue/tamponnée* par le V2xx d’un mouvement *physiquement consommé/terminé* ? Si non, quelle borne maximale d’incertitude impose le tampon ?
3. **Télémétrie de position en direct** : la position courante XYZ peut-elle être lue en continu pendant le mouvement, ou uniquement à l’arrêt / sur interrogation ponctuelle ?
4. **Pause / Hold et tampon de mouvement** : comment SB3 déclenche-t-il une pause ? Le tampon embarqué est-il gelé, purgé ou vidé sur décélération ?
5. **Preuve d’immobilité et intervention manuelle** : comment l’hôte sait-il de manière fiable que les axes sont réellement à l’arrêt, et un jogging manuel est-il accepté pendant une pause confirmée ?
6. **Variation dynamique d’avance (`feed override`)** : existe-t-elle au niveau du contrôleur V2xx, dans quelle plage, et s’applique-t-elle aux mouvements déjà tamponnés ou seulement aux suivants ?

## 4. Grille graduée prévue pour la campagne passive `M2`

Toutes les séquences de `M2` sont pilotées exclusivement par l’utilisateur dans SB3 sur le PC Windows, broche coupée et zone dégagée :

1. Ouverture de SB3, connexion et période de repos (identification des trames de maintien / polling).
2. Observation des états d’entrées numériques à l’arrêt (activation manuelle d’un contacteur ou mise en contact à la main de la platine Z sans mouvement).
3. Petits déplacements manuels en l’air, un axe à la fois (`X`, `Y`, `Z`).
4. Exécution en l’air d’un court fichier `.sbp` connu.
5. Séquence de pause (`Hold`), maintien à l’arrêt, reprise, arrêt/abandon, et variation d’avance si disponible dans SB3.

Chaque trace est associée à son horodatage, au geste exact dans SB3, aux octets observés et à un niveau de confiance (`CONFIRMED`, `STRONGLY_INFERRED`, `HYPOTHESIS`, `UNKNOWN`).
