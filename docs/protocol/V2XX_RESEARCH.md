# Recherche protocole ShopBot V2xx — Bilan `M1`

> **Statut : volet terrain `M1` intégré le 1er décembre 2026 ([R-002](../../roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)).**
> **Autorité matérielle : `LEVEL 0 — OFFLINE / PASSIVE ONLY`.**
> Aucun paquet n’a été envoyé par FabSBP vers le contrôleur. Tous les constats terrain proviennent de l’inspection statique du PC Windows 7 SB3, des photos de l’armoire et de l’énumération USB passive sur macOS.

## 1. Faits établis en `M1` (avec sources et niveaux de preuve)

| Sujet | Constat | Source | Confiance |
| --- | --- | --- | --- |
| Puce USB réelle (correction majeure) | La carte contrôleur **et** l’adaptateur broche n’utilisent **pas** une puce FTDI (`0403`), mais une puce **Silicon Labs CP210x** avec identifiants personnalisés ShopBot **`VID_10C4` / `PID_83C4`** et pilotes Windows `slabbus.sys` / `slabser.sys` v4.40.1.0 (ports COM virtuels WDM). | `01-systeme-et-usb.txt`, `01_SBbus.inf`, `02_SBw2k.inf`, `resultat-macos-usb.txt` | `CONFIRMED` |
| Architecture à **2 ports USB/COM** | La machine expose **deux** périphériques CP210x distincts distingués par leur numéro de série USB : (1) **`ShopBot Controller (COM6)`** (`SHOPBOTCONTROLLER…`, firmware **`222`**, carte `P/N 00249`) pour les mouvements/E/S, et (2) **`SpindleControl (COM7)`** (`SPINDLECONTROL…`) pour la commande dédiée du variateur VFD de la broche HSD. | `01-systeme-et-usb.txt`, `resultat-macos-usb.txt`, `FICHE_RELEVE_ATELIER.md` | `CONFIRMED` |
| Visibilité USB passive sur macOS (`26.5.2 arm64`) | macOS énumère parfaitement le périphérique `0x10C4:0x83C4` dans `IOUSB` (`ioreg`), mais ne crée **aucun** `/dev/cu.usbserial-*` automatiquement car le `PID 0x83C4` n’est pas dans la table par défaut d’Apple. | `resultat-macos-usb.txt` | `CONFIRMED` |
| Voie de transport Rust sur macOS | Comme le protocole USB du **Silicon Labs CP210x** (configuration baudrate/8N1/DTR/RTS via requêtes de contrôle USB standard + transferts Bulk IN/OUT) est public et largement documenté, FabSBP pourra ouvrir `0x10C4:0x83C4` directement en **espace utilisateur** (`rusb` / `nusb`) sur macOS, Windows et Linux, sans aucune extension noyau à installer, et distinguer `SHOPBOTCONTROLLER` de `SPINDLECONTROL` par leur descripteur de chaîne USB. | Spécification publique CP210x + `01-systeme-et-usb.txt` + `resultat-macos-usb.txt` | `STRONGLY_INFERRED` (à prouver en lecture seule en `M4.1`) |
| Distinction OpenSBP vs protocole filaire | OpenSBP (`.sbp`) est interprété par `Sb3.exe` (`3.8.42`) qui dialogue ensuite sur `COM6` (et `COM7` pour la vitesse broche `TR`) avec un protocole bas niveau propriétaire non documenté publiquement. | `shopbotdocs.com`, `02-inventaire-sb3.txt`, `01-systeme-et-usb.txt` | `CONFIRMED` |
| Distinction V2xx / SB3 vs FabMo / g2core | Le firmware `222` sur carte `P/N 00249` appartient à la génération V2xx/SB3 (et non FabMo/g2core). Aucun détail JSON/REST de FabMo ne s’applique ici. | `FICHE_RELEVE_ATELIER.md`, photo PCB, `gofabmo.org` | `CONFIRMED` |
| Écarts relevés dans les `.sbp` VCarve réels | Les 3 fichiers atelier (`contour-1.sbp`, `tr9.sbp`, `trophee.sbp`, générés par PartWorks/VCarve) utilisent systématiquement : `IF %(25)=0 THEN GOTO UNIT_ERROR`, `CN, 90`, `C9`, `&PWZorigin = Material Surface` ou `Table Surface`, `TR,<rpm>`, `C6`, `PAUSE 2`, `CG, ,X,Y,I,J,T,-1|1`, `C7`, `END`. | `tests/fixtures/sbp/atelier/*.sbp` | `CONFIRMED` |

## 2. Bilan des questions `M1`

| ID | Question | Statut après `M1` |
| --- | --- | --- |
| `Q-M1-01` | Modèle et révision exacts de la carte contrôleur | **`CONFIRMED`** : ShopBot `P/N 00249`, boîtier `PRSS052016I2SCB04414`, firmware **`222`** |
| `Q-M1-02` | `VID`/`PID` exacts et pilote Windows | **`CONFIRMED`** : Silicon Labs CP210x **`VID_10C4` / `PID_83C4`**, pilotes `slabbus`/`slabser` v4.40.1.0, 2 ports (`COM6` contrôleur + `COM7` `SpindleControl`) |
| `Q-M1-03` | Énumération USB passive macOS | **`CONFIRMED`** : visible dans `ioreg`, pas de `/dev/cu.*` automatique (PID personnalisé) → transport CP210x espace utilisateur privilégié |
| `Q-M1-04` | Brochage E/S et épaisseur platine Z | **`CONFIRMED`** : `IN1`=platine Z (`3.2 mm`), `IN2`=prox X (NC), `IN3`=prox Y (NC), `IN4`=Stop/E-Stop, `OUT1`=broche 1, `OUT4`=auxiliaire (rôle exact à vérifier) ; `IN5` câblé (rôle à confirmer) |
| `Q-M1-05` | Idiomes OpenSBP réels de l’atelier | **`CONFIRMED`** : 3 fichiers VCarve archivés et analysés (`tests/fixtures/sbp/atelier/`) |

## 3. Questions critiques ouvertes pour `M2` (`R-003` — Observation passive `USBPcap`)

> **Point important pour la campagne `M2`** : puisqu’il y a **deux** liaisons USB (`COM6` contrôleur + `COM7` `SpindleControl`), la capture `USBPcap` sous Windows 7 permettra d’observer **les deux flux séparément** (en commençant par `COM6` seul, broche coupée, puis en identifiant ce que `TR` envoie sur `COM7` lors d’une étape dédiée).

| ID | Question critique à trancher en `M2` | Statut |
| --- | --- | --- |
| `Q-M2-01` | Paramètres série CP210x (baudrate, 8N1, contrôle de flux) et cadrage des trames sur `COM6` (`SHOPBOTCONTROLLER`) | `UNKNOWN` |
| `Q-M2-02` | **Acquittement vs exécution physique** : la carte firmware `222` renvoie-t-elle uniquement un ACK de réception/tampon ou un marqueur de mouvement consommé/terminé ? | `UNKNOWN` |
| `Q-M2-03` | Télémétrie de position XYZ en direct pendant un déplacement vs uniquement à l’arrêt / sur polling | `UNKNOWN` |
| `Q-M2-04` | Comportement du tampon lors d’une pause (`Hold` / barre Espace) dans SB3 (gel, décélération, purge) | `UNKNOWN` |
| `Q-M2-05` | Indicateur d’immobilité physique fiable et possibilité de jogger manuellement après un `Hold` confirmé | `UNKNOWN` |
| `Q-M2-06` | Existence et comportement d’une variation d’avance dynamique (`feed override`) côté firmware `222` | `UNKNOWN` |
| `Q-M2-07` | Protocole de la liaison secondaire `SpindleControl (COM7)` (probablement Modbus RTU RS-485 vers le VFD HSD pour la consigne `TR` et la lecture d’état/défaut VFD) et rôle exact de `OUT4` et `IN5` | `UNKNOWN` |
