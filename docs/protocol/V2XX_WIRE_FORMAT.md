# Spécification empirique du protocole filaire — ShopBot V2xx (firmware `222`)

> **Statut : établi sur preuves réelles `M2` ([R-003](../../roadmap/items/R-003-m2-observation-passive-des-communications.md)) le 1er décembre 2026.**
> **Autorité matérielle pendant la collecte : `LEVEL 1 — PASSIVE OBSERVATION`** (captures `USBPcap` passives sur Windows 7 Pro 64-bit / SB3 `3.8.42` ; zéro octet émis par FabSBP ; retour nominal SB3 confirmé).
> **Captures brutes** : conservées localement hors Git dans `docs/protocol/collecte-m2/captures/*.pcapng` (8 fichiers, 4,2 Mo, bloqués par `.gitignore`, incluant `07-xy0.pcapng` pour le référencement XY `C3` et `08-spindle.pcapng` pour la broche `COM7`). Échantillons annotés pour `M3.2` : [samples/m2-annotated-samples.json](samples/m2-annotated-samples.json).

---

## 1. Synthèse exécutive — Verdict sur les 6 critères critiques

| # | Critère critique (`R-003` / `M4.2`) | Constat empirique sur le contrôleur V2xx (fw `222`) | Confiance |
| --- | --- | --- | --- |
| 1 | **Transport et cadrage** | Pont **Silicon Labs CP210x (`VID_10C4` / `PID_83C4`)** à **`921 600 bps`, `8N1`**, `BULK OUT ep 0x01` / `BULK IN ep 0x81`, protocole binaire non chiffré : commandes de contrôle `6 octets` → statut `50 octets` ; blocs de flux de pas `128 / 192 / 1024 octets` terminés par somme de contrôle `SUM mod 256` (vérifiée **507/507 = 100 %** sur les 7 captures). | `CONFIRMED` |
| 2 | **Acquittement vs exécution physique** | **Distinction nette et fiable :** les retours `6 octets` (`ACK6`) durant le flux confirment la **réception dans la file tampon circulaire (8 emplacements)** (`ack[0]` = emplacements libres `7..1`, `ack[1]` = numéro de bloc), et **non** l’exécution physique ; l’**exécution physique réelle** est confirmée indépendamment par les **compteurs matériels 32 bits `X, Y, Z` et le compteur cumulé `tot`** dans la trame de statut `50 octets` (`ST50`), exacts au pas près (`±0 pas`). | `CONFIRMED` |
| 3 | **Télémétrie de position et E/S** | Chaque `ST50` (~10 Hz au repos, ~1 ms de latence) renvoie les **positions matérielles `X, Y, Z` en pas signés 32 bits big-endian** (`bytes[18..29]`), le miroir des sorties (`byte[49]`, `OUT1=0x01`, `OUT4=0x08`) et la **carte exacte des entrées `IN1`–`IN4`** dans `ST50[1]` / `ACK6[2]` (`bit 4 = IN1` platine Z, `bit 5 = IN2` prox X, `bit 6 = IN3` prox Y, `bit 7 = IN4` Stop). | `CONFIRMED` (`XYZ`, `OUT1`/`OUT4`, `IN1`–`IN4`) / `UNKNOWN` (`IN5`–`IN12`) |
| 4 | **Comportement du tampon en pause (`Hold`)** | En usinage (`192 octets` ≈ `176 ms`/bloc à `15 mm/s`), la pause est pilotée par l’hôte qui génère une **rampe de décélération propre** dans le bloc suivant clos par `0x78` ; les quelques blocs déjà en file se vident en `< 1 s`, `ST50` confirme la position physique exacte d’arrêt (`±0 pas`), puis SB3 relève Z et coupe les sorties. | `CONFIRMED` |
| 5 | **Preuve d’immobilité** | À la fin du flux (arrêt normal, pause ou contact sonde `IN1`), la carte répond par `ST50` avec `bytes[3..5]` indiquant l’achèvement puis retombant à `00 00 00` au sondage suivant, et des compteurs `XYZ` / `tot` strictement stationnaires. | `CONFIRMED` (en fin de flux) / `STRONGLY_INFERRED` (sémantique fine de `byte[3..4]`) |
| 6 | **Surcharge d’avance (`Feed override`) & broche (`COM7`)** | **Avance live** : comme l’hôte génère lui-même les périodes de pas par blocs de `192 octets`, **FabSBP peut moduler l’avance en direct** sans aucune fonction firmware spécifique (latence = profondeur tampon active). **Broche** : `OUT1` (`COM6`) commande Marche/Arrêt (`CONFIRMED`), et **`COM7` (`SpindleControl`, CP210x `9600 bps 8N1`) parle Modbus RTU standard (esclave `0x01`, CRC-16/MODBUS)** : écriture RPM directe dans le registre `0x0280` (FC `0x10`) et relecture de la consigne dans le registre `0x0023` (FC `0x03`) ! | `STRONGLY_INFERRED` (override hôte) / `CONFIRMED` (`OUT1` + Modbus RTU `COM7`) |

---

## 2. Couche transport USB / CP210x (`CONFIRMED`)

Observé dans `01-ouverture-repos.pcapng` sur `dev=2` (`ShopBot Controller`, `COM6`, `VID_10C4 / PID_83C4`, endpoints `0x01` OUT et `0x81` IN, paquets max 64 octets) :

1. **Séquence d’initialisation CP210x (requêtes de contrôle vendeur `bmRequestType = 0x41` / `0xC1`)** :
   - `RESET` (`bReq = 0x11`, `wVal = 0x0000`)
   - `IFC_ENABLE` (`bReq = 0x00`, `wVal = 0x0001`)
   - `SET_BAUDDIV` (`bReq = 0x01`, `wVal = 0x0004`) → **`3 686 400 / 4 = 921 600 bps`** *(précédé d’un réglage transitoire à `0x00C0` = `19 200 bps` lors de l’ouverture Windows)*
   - `SET_LINE_CTL` (`bReq = 0x03`, `wVal = 0x0800`) → **`8N1`** (8 bits, aucune parité, 1 bit d’arrêt)
   - `SET_MHS` (`bReq = 0x07`, `wVal = 0x0200` puis `0x0100`) → DTR=0, RTS=0
   - `SET_CHARS` (`bReq = 0x19`, data `00 00 00 00 11 13`)
   - `SET_FLOW` (`bReq = 0x13`, data `00 00 00 00 00 00 00 80 10 00 00 00 10 00 00 00`)
   - `PURGE` (`bReq = 0x12`, `wVal = 0x0008`)
2. **Conséquence directe pour macOS / Linux / Windows** :
   - Aucun pilote noyau propriétaire requis sur macOS : `rusb` / `nusb` peut émettre ces 8 requêtes CP210x standard en espace utilisateur sur l’interface `0x10C4:0x83C4` identifiée par le numéro de série USB `SHOPBOTCONTROLLER…`.

---

## 3. Commandes de contrôle hôte → carte (`BULK OUT`, 6 ou 38 octets)

Toutes les commandes de contrôle de 6 octets provoquent une réponse immédiate (~1 ms) de `50 octets` (`ST50`), sauf `0x80` qui renvoie `64 octets` :

| Opcode (`OUT`) | Taille | Format observé (hex) | Rôle établi | Confiance |
| --- | --- | --- | --- | --- |
| `0xE0` | 6 B | `e0 ff ff ff ff ff` | **Sondage d’état** (~10 Hz au repos) → renvoie `ST50` (50 B) | `CONFIRMED` |
| `0x80` | 6 B | `80 40 ff ff ff ff` | **Lecture identité / EEPROM** (`0x40` = 64 B) → renvoie `64 B` ASCII (`PRSS052016I2S"(04414??? XXXXXX 0 212RBKMachines 3D…`) | `CONFIRMED` |
| `0x81` | 38 B | `81 ff ff ff ff ff` + `8 × i32 BE` | **Écriture des registres de position matériels (en pas)** : vérifié lors du palpage Z `02` (`Z = 289` = `3,20 mm`) et de la mise à zéro en l’air `04` (`0, 0, 0`) → renvoie `ST50` mis à jour immédiatement | `CONFIRMED` |
| `0xF0` | 6 B | `f0 <out_lo> <out_hi> ff ff ff` | **Commande des sorties numériques** : `0x00`=tout OFF, `0x08`=`OUT4` ON, `0x09`=`OUT1`+`OUT4` ON ; reflété immédiatement dans `ST50[49]` | `CONFIRMED` |
| `0xF9` | 6 B | `f9 07 <len_hi> <len_lo> ff ff` | **Configuration de la taille des blocs de flux de mouvement** (`payload_len = (len_hi << 8) | len_lo`, bloc total = `payload_len + 1` octet de somme de contrôle) : `03 ff` = `1024 B` (rapides/jog), `00 bf` = `192 B` (coupe), `00 7f` = `128 B` (palpage Z) | `CONFIRMED` |
| `0xE1` | 6 B | `e1 11 11 11 ff ff` | Initialisation / remise à zéro des compteurs ou configuration axes au démarrage et après `0x81` | `STRONGLY_INFERRED` |
| `0x90` | 6 B | `90 04 ff ff ff ff` | Paramétrage matériel au démarrage (ex. nombre d’axes / mode) | `HYPOTHESIS` |
| `0xC0` / `0xC1` | 6 B | `c0 00 00 00 00 ff` / `c1 00 00 ff ff ff` | Initialisation / réinitialisation de session et arrêt propre de tâche | `STRONGLY_INFERRED` |
| `0xDC` | 6 B | `dc 00 00 00 ff ff` | Envoyé 3× à `0,5 s` d’intervalle juste avant le début d’un fichier `.sbp`, d’un palpage Z ou d’une reprise (pré-armement / watchdog ?) | `HYPOTHESIS` |
| `0xFB` | 6 B | `fb ff ff 15 f0 00` | Envoyé en fin de session / fin de fichier / abandon avant `f0 00 00` (arrêt propre / désarmement) | `STRONGLY_INFERRED` |

---

## 4. Structure de la trame d’état 50 octets (`ST50`, `BULK IN`)

Analyse exhaustive sur **2 786 trames `ST50`** issues des 6 captures :

| Octets | Type | Valeurs observées | Signification | Confiance |
| --- | --- | --- | --- | --- |
| `[0]` | `u8` | `0xDE` (`222`) constant | **Version firmware contrôleur** (`222`) | `CONFIRMED` |
| `[1]` | `u8` | `0x0F`, `0x1F`, `0x2F`, `0x4F`, `0x8F` | **Entrées numériques `IN1`–`IN4`** (`0x0F` = repos) : **`bit 4 (0x10)` = `IN1` (platine Z)**, **`bit 5 (0x20)` = `IN2` (prox X NC)**, **`bit 6 (0x40)` = `IN3` (prox Y NC)**, **`bit 7 (0x80)` = `IN4` (Stop/Pause)** — confirmé sur `02`, `05` et `07` | `CONFIRMED` |
| `[2]` | `u8` | `0x0F` | **Entrées numériques (banque haute)** | `STRONGLY_INFERRED` |
| `[3..5]` | `3 × u8` | `00 00 00` au repos ; non nul sur le 1er `ST50` après un flux (ex. `3c 07 07` après 7 blocs, `59 04 05` après 5 blocs, `7b 04 23` après 35 blocs, `00 00 53` après arrêt sur sonde à 83 blocs) | **Compte-rendu de fin de flux** : `byte[5]` = nombre de blocs reçus (`mod 256`), `byte[4]` = état/blocs consommés, `byte[3]` = diagnostic/résidu ; remis à `00 00 00` au sondage suivant | `CONFIRMED` (`byte[5]`) / `STRONGLY_INFERRED` (`byte[3..4]`) |
| `[8..9]`, `[10..11]` | `2 × u16 BE` | `0x0818..0x081B` (`2072..2075`), `0x02F5..0x02F9` (`757..761`) | Mesures analogiques / tensions internes légèrement fluctuantes | `HYPOTHESIS` |
| `[16..17]` | `2 × u8` | `ff ff` | Constant (non utilisé / masque) | `UNKNOWN` |
| `[18..21]` | **`i32 BE`** | Ex. `0`, `2166` (`30,01 mm`), `2887` (`40,00 mm`) | **Position matérielle axe X en pas** (`72,183661 pas/mm`, exact à `±0 pas`) | `CONFIRMED` |
| `[22..25]` | **`i32 BE`** | Ex. `0`, `2166` (`30,01 mm`), `2176` (`30,15 mm`), `494` (`6,84 mm`) | **Position matérielle axe Y en pas** (`72,183661 pas/mm`, exact à `±0 pas`) | `CONFIRMED` |
| `[26..29]` | **`i32 BE`** | Ex. `-9200` (`-101,96 mm`), `289` (`3,20 mm`), `902` (`10,00 mm`), `1805` (`20,00 mm`), `2292` (`25,40 mm`), `3609` (`40,00 mm`) | **Position matérielle axe Z en pas** (`90,229567 pas/mm`, exact à `±0 pas`) | `CONFIRMED` |
| `[30..43]` | `14 × u8` | `00` | Axes supplémentaires (A, B, C…) inutilisés sur cette machine 3 axes | `STRONGLY_INFERRED` |
| `[44..45]` | **`u16 BE`** | Incrémenté exactement du nombre total d’événements de pas exécutés (remis à `0` après `0x81`) | **Compteur cumulé de pas exécutés (`mod 65536`)** — vérifié à `±0 pas` sur `02`, `03`, `04` (`+16 534 pas`) et `05` | `CONFIRMED` |
| `[49]` | **`u8`** | `0x00`, `0x08`, `0x09` | **Miroir exact des sorties numériques `OUT1..OUT8`** (`bit 0` = `OUT1` broche, `bit 3` = `OUT4`) | `CONFIRMED` |

---

## 5. Protocole de flux de mouvement, tampon circulaire et acquittements (`CONFIRMED`)

### 5.1 Cadrage des blocs et somme de contrôle

- Avant chaque mouvement ou groupe de segments, l’hôte configure la taille de bloc via `0xF9` :
  - **`1024 octets`** (`1023` octets utiles + `1` octet checksum) : jogs et rapides (`03`, `04`).
  - **`192 octets`** (`191` octets utiles + `1` octet checksum) : mouvements d’usinage (`04`, `05`).
  - **`128 octets`** (`127` octets utiles + `1` octet checksum) : descentes de palpage Z (`02`).
- **Somme de contrôle (dernier octet du bloc)** : `checksum = sum(payload[0..N-1]) & 0xFF`. Vérifiée sur **507 / 507 blocs (100 %)** sur les 7 captures (`CONFIRMED`).
- **Purge pré-flux** : SB3 émet une requête CP210x `PURGE` (`bReq = 0x12, wVal = 0x0008`) juste avant chaque lancement de flux de mouvement (`CONFIRMED`, `07-xy0.pcapng`).

### 5.2 Contrôle de flux par paquets `ACK6` (`BULK IN`, 6 octets)

Après chaque bloc de mouvement reçu, la carte renvoie un paquet `ACK6` de 6 octets :

```text
ack[0] : emplacements libres restants dans la file tampon circulaire de 8 emplacements (0x07 → 0x01)
ack[1] : compteur de blocs reçus pour le flux courant (0x01, 0x02, ..., mod 256)
ack[2] : copie temps réel de ST50[1] (entrées numériques pendant le mouvement ; 0x0F / 0x1F ; bit 7 = 0x80 observé juste avant Pause 1 & Pause 2 dans 05)
ack[3] : copie temps réel de ST50[2] (0x0F)
ack[4] : progression / indicateur interne de consommation
ack[5] : 0x00
```

- **Observation temporelle décisive (`05-pause-reprise-abandon`)** : en régime établi (`192 B` à `15 mm/s` = `1082,75 pas/s`), les `ACK6` reviennent toutes les **`176,0 ms`** (`191 pas / 1082,75 pas/s = 176,4 ms`) avec `ack[0] = 0x01` (7 emplacements occupés sur 8, soit ~`1,23 s` tamponnées). L’hôte maintient le débit sur le rythme de libération des emplacements du tampon (`CONFIRMED`).

### 5.3 Bytecode de génération de pas et horloge matérielle (`7,3728 MHz`)

Le flux concaténé (en retirant le dernier octet de checksum de chaque bloc) est un **programme de pas déterministe** entièrement décodé avec **0 octet inconnu** et **`±0 pas` d’erreur** sur tous les jogs (`03`), le palpage Z (`02`), le carré + arc `CG` (`04`) et les pauses/reprises (`05`) :

| Séquence d’octets | Longueur | Sémantique | Confiance |
| --- | --- | --- | --- |
| `74 00` | 2 B | En-tête de début de flux / début de segment interpolé | `CONFIRMED` |
| `78` (+ bourrage `00…`) | 1 B | Marqueur de fin de flux (suivi de zéros jusqu’à la fin du bloc) | `CONFIRMED` |
| `40 <dir> <exp_hi> <exp_lo> <mask_hi> <mask_lo> <t_hi> <t_lo>` | 8 B | **Direction + arrêt matériel sur entrée + rechargement timer 16 bits (`t_hi ∈ 0x80..0xEF`)** : `<dir>` bit 0 = `+X`, bit 1 = `+Y`, bit 2 = `+Z`. **Arrêt matériel immédiat dès `(ST50[1] ^ exp_lo) & mask_lo != 0`** : vérifié sur `02` (`exp_lo=0x10, mask_lo=0x10` → arrêt sur `IN1` actif bas), `07` X (`exp_lo=0x00, mask_lo=0x20` → arrêt sur `IN2` actif haut), `07` Y (`exp_lo=0x00, mask_lo=0x40` → arrêt sur `IN3` actif haut) et mouvements normaux (`00 00` / `00 00`). | `CONFIRMED` |
| `<6x> <t_lo>` (`60..6F`) | 2 B | **Rechargement timer 16 bits rapide (forme courte sans changement de direction)** : correspond à `t_hi = byte | 0x90` (`0xF0..0xFF`), continuité mathématique exacte vérifiée au passage `0xEFF3 → 0x600B` (`+0x18` ticks) | `CONFIRMED` |
| `<mask>` (`0x02..0x3E`, bit 0 = `0`) | 1 B | **Impulsion de pas immédiate** : `0x02`=X, `0x04`=Y, `0x06`=X+Y simultanés, `0x08`=Z | `CONFIRMED` |
| `<mask | 0x01> <phase>` (`0x03`, `0x05`) | 2 B | **Interpolation sous-pas bi-axe XY (observé dans l’arc `CG` de `04`)** : `0x03 <sub_byte>` = pas majeur X + pas mineur Y différé de `(256 - sub_byte)/256` période ; `0x05 <sub_byte>` = pas majeur Y + pas mineur X différé. Plage exacte observée `sub_byte ∈ 0x04..=0xFE` (`0x06` simultané aux bornes). Vérifié à `±0 pas` sur `6 456 B` (`833 × 0x03`, `798 × 0x05`, `+2887 X`, `+1443 / -1443 Y`) dans les quadrants `dir=0x03` et `dir=0x01`. | `CONFIRMED` |

- **Horloge du timer matériel (`STRONGLY_INFERRED`, précision < 0,3 %)** :
  - En régime établi `15,0 mm/s` (`1082,755 pas/s` sur X), le mot timer vaut `0xE57A` (`65536 - 58746 = 6790` ticks), donnant **`7 351 907 Hz` ≈ quartz standard `7,3728 MHz`** (`7 372 800 Hz = 8 × 921 600 bps` exactement !).
  - Au régime jog `03` (`0x6B83` → `0xFB83`, `65536 - 64387 = 1149` ticks) : `7 372 800 / 1149 = 6416,7 pas/s` = `88,9 mm/s` (`3,5 po/s`).

---

## 6. Comportement en pause, reprise, abandon et palpage Z (`CONFIRMED`)

- **Pause (`05-pause-reprise-abandon`)** :
  1. Dès la demande de pause, l’hôte émet une rampe de décélération complète dans le bloc `192 B` suivant clos par `0x78`.
  2. La carte vide les quelques blocs restants en `< 0,9 s` et renvoie `ST50` avec les coordonnées matérielles exactes d’arrêt (`(2887, 2176, 902)` = `(40,00, 30,15, 10,00) mm`, **`±0 pas`**).
  3. SB3 lance alors un flux court de remontée Z (`+1390 pas` → `25,40 mm`) et coupe les sorties (`f0 00 00`).
- **Reprise (`05`)** : SB3 réactive les sorties, redescend Z (`-1390 pas` → `10,00 mm`) et reprend exactement depuis `(2887, 2176, 902)`.
- **Abandon (`05`)** : après la décélération et la remontée Z à `(0, 494, 2292)`, SB3 envoie `c0 00 00 00 00 ff`, `fb ff ff 15 f0 00`, `f0 00 00 ff ff ff`.
- **Palpage Z sur `IN1` (`02-entrees-statut-16h40`)** :
  1. Flux `128 B` de descente lente avec arrêt matériel armé sur `IN1` (`exp_lo=0x10, mask_lo=0x10`).
  2. Au contact platine Z, `ack[2]` bascule de `0x1F → 0x0F`, le contrôleur **interrompt immédiatement la descente à `Z = -9200 pas`** (`-101,96 mm`) et renvoie `ST50` exact.
  3. SB3 envoie `0x81` (38 B) avec `Z = +289 pas` (`3,20 mm`), puis remonte de `+2003 pas` à `2292` (`25,40 mm`), puis exécute une seconde passe lente de confirmation qui retombe exactement sur `289 pas`.
- **Référencement matériel XY (`C3`, `07-xy0.pcapng`)** :
  1. **Axe X (`IN2`, bit 5 `0x20`)** : approche rapide `-X` (`1024 B`, `exp_lo=0x00, mask_lo=0x20`), arrêt matériel immédiat à `0x2F` (`X=-16844`) → `0x81` fixe `X = -94 pas` (`-1,30 mm`, décalage capteur X) → recul `+25,4 mm` (`+1834 pas`) → approche lente `192 B` (répétabilité **`-97 pas` soit `0,04 mm`**) → `0x81` fixe `X = -94` → retour `+94 pas` à **`X = 0,00 mm`**.
  2. **Axe Y (`IN3`, bit 6 `0x40`)** : approche rapide `-Y` (`1024 B`, `exp_lo=0x00, mask_lo=0x40`), arrêt matériel immédiat à `0x4F` (`Y=-34711`) → `0x81` fixe `Y = -72 pas` (`-1,00 mm`, décalage capteur Y) → recul `+25,4 mm` (`+1833 pas`) → approche lente `192 B` (répétabilité **`-69 pas` soit `0,04 mm`**) → `0x81` fixe `Y = -72` → retour `+72 pas` à **`Y = 0,00 mm`**.
- **Fermeture propre de SB3 (`07-xy0.pcapng`)** : `c0 00 00 00 00 ff` → `fb ff ff 15 f0 00` → `f0 00 00 ff ff ff` (sorties coupées) → requête CP210x `IFC_ENABLE` (`bReq = 0x00, wVal = 0x0000`). À la réouverture, SB3 restaure la dernière position sauvegardée dans le contrôleur via `0x81`.

---

## 7. Protocole complet de `SpindleControl (COM7)` — Modbus RTU (`CONFIRMED`, `08-spindle.pcapng`)

- **Transport USB / CP210x (`dev=3`, `SPINDLECONTROL000000…`, `VID_10C4 / PID_83C4`)** :
  - `SET_BAUDDIV = 0x0180` → **`9 600 bps`**, `SET_LINE_CTL = 0x0800` → **`8N1`**, `DTR=1 / RTS=1` (`SET_MHS 0x0202`, `0x0101`).
- **Protocole applicatif : Modbus RTU standard** (adresse esclave `0x01`, contrôle **CRC-16/MODBUS** vérifié 5/5 sur toutes les trames) :
  - **Lecture vitesse / consigne courante (FC `0x03` Read Holding Registers, registre `0x0023`, 1 mot)** :
    - Requête (`8 B`) : `01 03 00 23 00 01 75 c0` (envoyée toutes les `3 s` par `Spindle Control.exe`)
    - Réponse (`7 B`) : `01 03 02 <rpm_hi> <rpm_lo> <crc_lo> <crc_hi>` — valeurs observées : `0x2EE7` (`12 007 tr/min`), `0x2710` (`10 000 tr/min`), `0x2EE0` (`12 000 tr/min`).
  - **Écriture consigne RPM directe (FC `0x10` Write Multiple Registers, registre `0x0280`, 1 mot)** :
    - `10 000 tr/min` (`0x2710`) : `OUT` `01 10 02 80 00 01 02 27 10 80 6c` → `IN` `01 10 02 80 00 01 01 99` (ACK)
    - `12 000 tr/min` (`0x2EE0`) : `OUT` `01 10 02 80 00 01 02 2e e0 86 78` → `IN` `01 10 02 80 00 01 01 99` (ACK)
- **Conséquence directe pour FabSBP** : FabSBP pourra piloter **en natif** à la fois Marche/Arrêt broche (`OUT1` sur `COM6`) **et** la consigne RPM + relecture de confirmation (`Modbus RTU` sur `COM7`, `0x0280` / `0x0023`) sans utilitaire externe !

---

## 8. Questions résiduelles pour `M3.2` et `M4.1`

**Complément du 7 décembre 2026 au point 1.** Sur la ShopBot de l’atelier, `IN5` correspond au bit 0 de `ST50[1]` (`0x01`). Le contact mécanique Z installé donne 0 au repos et 1 à l’appui (`CONFIRMED`, trois cycles manuels). Pour cette entrée, la correspondance dans `ACK6` reste à vérifier. [Relevé et limites de l’essai](TEST_PROTOCOL_M4_1.md#6-relevé-atelier-du-7-décembre-2026--fin-de-course-mécanique-z-sur-in5)

1. Cartographie bit-à-borne des entrées secondaires **`IN5`–`IN12`** (notamment le fil rouge câblé sur `IN5`) — `IN1`–`IN4` sont `CONFIRMED` (`0x10`, `0x20`, `0x40`, `0x80` dans `ST50[1]`).
2. Rôle exact des octets `0x90 04`, `0xDC 00 00 00`, `0xFB ff ff 15 f0 00` et `ST50[3..4]`.
3. Plancher RPM minimal sécuritaire du variateur VFD / broche HSD (à confirmer avant `M15`).
