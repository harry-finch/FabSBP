# Recherche protocole ShopBot V2xx — État statique (`M1`)

> **Statut : volet hors ligne de `M1` ([R-002](../../roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)).**
> **Autorité matérielle : `LEVEL 0 — OFFLINE / PASSIVE ONLY`.**
> Aucun échange actif n’a été initié avec le contrôleur ; les constats terrain du poste Windows SB3 et du Mac viendront compléter ce document dès retour de la collecte ([collecte-m1/](../hardware/collecte-m1/README.md)).

## 1. Synthèse de la recherche documentaire publique

| Sujet | Constat documentaire | Source | Confiance |
| --- | --- | --- | --- |
| Génération de carte V2xx | Les cartes ShopBot série V2xx (ex. V201, V203, V204, V205, V210) succèdent aux anciennes cartes PRT (`xplor52`) et intègrent un microcontrôleur embarqué avec tampon matériel, piloté par USB depuis le logiciel Windows SB3. | Documentation ShopBot (`shopbottools.com`, `shopbotdocs.com`) | `STRONGLY_INFERRED` (modèle exact de notre machine à confirmer en `M1`) |
| Couche USB / FTDI | Les cartes V2xx s’appuient sur une puce USB **FTDI** (`VID_0403`) avec un dossier de pilotes spécifique livré avec SB3 (typiquement `Drivers\ShopBotControllerV201`), mappant souvent la carte sous Windows en `ShopBot Controller (COM#)` et/ou via `ftd2xx.dll` (D2XX / VCP). | Documentation pilotes ShopBot et notes communautaires (`shopbottools.com`, `lvl1.org`) | `STRONGLY_INFERRED` (`PID` exact et mode D2XX vs VCP à confirmer en `M1`/`M2`) |
| Distinction OpenSBP vs protocole filaire | **OpenSBP** (`.sbp`) est le langage de haut niveau (lisible, ouvert) interprété côté PC par `Sb3.exe`. Le protocole bas niveau envoyé sur le câble USB vers la carte V2xx est un protocole propriétaire non documenté publiquement. | `opensbp.com`, `github.com/ShopBotTools`, `shopbotdocs.com` | `CONFIRMED` |
| Distinction V2xx / SB3 vs FabMo / g2core | **FabMo** (`FabMo-G2-Core`, issu de `TinyG`/`g2core` sur ARM 32 bits avec API JSON/REST et courbes en S) appartient à une génération matérielle différente. Aucun détail de protocole FabMo/g2core ne doit être transposé à une carte V2xx sans preuve directe. | `gofabmo.org`, `synthetos.com`, `shopbottools.com` | `CONFIRMED` |
| Arborescence de configuration SB3 | Sous Windows, SB3 stocke généralement ses routines et variables dans `C:\SbParts\` et `C:\SbParts\Custom\` (`my_variables.sbc`, `SHOPBOT.INI`, profils `.sbc`, macros `C2`, `C3`, `C6`, `C7`). | `shopbotdocs.com`, `opensbp.com` | `STRONGLY_INFERRED` (arborescence réelle du poste atelier à relever en `M1`) |
| Conventions OpenSBP des routines `C*` | Dans les installations PRS courantes : `C2` = mise à zéro Z sur platine de palpage, `C3` = référencement XY sur capteurs de proximité, `C6` = démarrage broche, `C7` = arrêt broche ; le comportement exact dépend des macros `.sbp` présentes dans `SbParts`. | Documentation ShopBot / OpenSBP | `STRONGLY_INFERRED` (macros réelles du poste atelier à lire en `M1`) |
| Projets open-source communautaires | Aucune spécification publique complète du protocole binaire V2xx n’est disponible sur GitHub. Les dépôts recensés couvrent surtout OpenSBP (`ShopBotTools`), l’exécution de SB3 sous Linux/Wine (`marshallmassengill/shopbot-linux`), d’anciennes cartes `Xplor` ou des rétrofits matériels (GRBL/FabMo). | Recherche GitHub / web (2026-11-29) | `CONFIRMED` |

## 2. Conséquences immédiates pour l’architecture et le test sur macOS

1. **Point d’attention critique macOS (`VID_0403` + `PID` potentiel personnalisé)** :
   - Si la carte V2xx utilise un `PID` FTDI personnalisé (défini dans le `.inf` de `ShopBotControllerV201`), macOS peut reconnaître le périphérique USB au niveau bus (`ioreg` / `system_profiler`) **sans** créer automatiquement de port série `/dev/cu.usbserial-*`.
   - Dans ce cas, l’accès sur macOS passerait par USB en espace utilisateur (`rusb` / `libftdi`) ou `D2XX`, sans extension noyau. L’inspection des `.inf` sur Windows + l’énumération USB passive sur le Mac en `M1` trancheront immédiatement ce point sans envoyer le moindre octet.
2. **Règle absolue sur le micrologiciel** :
   - Ne jamais tenter d’extraction/dump du microcontrôleur V2xx ni d’opération `Install Firmware`. L’analyse en boîte noire par observation passive sous Windows (`M2`) est la seule voie sûre.
3. **Validation de notre stratégie `M4.2` (`ADR-0002`)** :
   - L’absence de documentation publique du protocole V2xx confirme la pertinence de notre porte de viabilité `M4.2` (`A/B/C/D`) et du dé-risquage `M10`/`M11` avant la grosse UI.

## 3. Questions ouvertes priorisées

### 3.1 À lever dès le volet terrain de `M1` (statique / passif)

| ID | Question | Comment la lever en `M1` | Statut |
| --- | --- | --- | --- |
| `Q-M1-01` | Quel est le modèle et la révision exacts de la carte contrôleur (ex. V203, V205, V210) ? | Photo de la carte dans l’armoire + inventaire SB3 | `UNKNOWN` |
| `Q-M1-02` | Quels sont les `VID` et `PID` exacts, et SB3 utilise-t-il `ftd2xx.dll` (D2XX), un port `COM` virtuel (VCP), ou les deux ? | `collecte-windows-sb3.ps1` (PnP + fichiers `.inf` + liste DLL) | `UNKNOWN` |
| `Q-M1-03` | Comment macOS énumère-t-il passivement la carte au branchement USB (création ou non de `/dev/cu.*`) ? | `collecte-macos-usb.sh` (passif, broche coupée, sans ouvrir de port) | `UNKNOWN` |
| `Q-M1-04` | Quels numéros d’entrées/sorties sont configurés pour fins de course X/Y, platine Z, broche VFD et E-Stop, et quelle est l’épaisseur réelle de la platine Z ? | Photos bornier + `my_variables.sbc` / `.sbc` / `C2`/`C3`/`C6`/`C7` + mesure pied à coulisse | `UNKNOWN` |
| `Q-M1-05` | Quelles commandes OpenSBP et macros `C*` apparaissent dans les fichiers `.sbp` réels de l’atelier ? | Collecte de 3 à 5 fichiers `.sbp` représentatifs dans `tests/fixtures/sbp/` | `UNKNOWN` |

### 3.2 À lever en `M2` (observation passive SB3 ↔ V2xx) et `M4.1` (lecture seule macOS)

| ID | Question critique | Statut |
| --- | --- | --- |
| `Q-M2-01` | Quel est le cadrage sur le fil (ASCII vs binaire, en-têtes, séquences, checksums, débit/paramètres FTDI) ? | `UNKNOWN` |
| `Q-M2-02` | **Acquittement vs exécution physique** : le contrôleur signale-t-il uniquement la réception en tampon ou aussi la consommation/fin physique d’un mouvement ? | `UNKNOWN` |
| `Q-M2-03` | Le contrôleur fournit-il une position XYZ temps réel pendant le mouvement, ou uniquement sur interrogation / à l’arrêt ? | `UNKNOWN` |
| `Q-M2-04` | Comment se comporte le tampon lors d’une pause (`Hold`) dans SB3 (gel, décélération, vidage) ? | `UNKNOWN` |
| `Q-M2-05` | Comment l’hôte confirme-t-il l’immobilité physique, et le jogging manuel est-il possible après un `Hold` confirmé ? | `UNKNOWN` |
| `Q-M2-06` | Une surcharge d’avance dynamique (`feed override`) existe-t-elle au niveau V2xx, et affecte-t-elle les mouvements déjà tamponnés ? | `UNKNOWN` |
