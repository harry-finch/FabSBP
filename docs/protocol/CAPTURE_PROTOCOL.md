# Protocole de capture passive `M2` (`R-003`) — ShopBot V2xx (`COM6` & `COM7`)

> **Niveau d’autorité matérielle : `LEVEL 1 — PASSIVE OBSERVATION`**
>
> Pendant toute la durée de `M2`, **SB3 reste l’unique logiciel autorisé à parler au contrôleur ShopBot**. FabSBP, ses scripts et tout outil tiers n’émettent **aucun octet** vers `COM6` ni `COM7`. L’opérateur commande uniquement la machine depuis SB3, en zone dégagée et en l’air.

## 1. Objectif de `M2`

Capturer passivement sur le PC Windows 7 Pro 64-bit les échanges USB entre **SB3 `3.8.42`** et les deux interfaces **Silicon Labs CP210x (`VID_10C4` / `PID_83C4`)** confirmées en `M1` :

1. **`ShopBot Controller` (`COM6`)** — carte V2xx (`P/N 00249`, firmware `222`, `SHOPBOTCONTROLLER0000000000000000001_00`).
2. **`SpindleControl` (`COM7`)** — liaison USB dédiée au variateur de broche (`SPINDLECONTROL0000000000000000000001_00`).

Ces captures `.pcapng` permettront d’établir dans `docs/protocol/V2XX_WIRE_FORMAT.md` les **6 critères décisifs** de la porte de viabilité `M4.2` (`R-023`) :

1. **Transport et cadrage** : requêtes USB de contrôle CP210x (`SET_BAUDRATE`, format série, lignes DTR/RTS) et délimiteurs/structures des trames `BULK OUT` / `BULK IN`.
2. **Acquittement vs exécution physique** : le contrôleur signale-t-il uniquement la réception dans son tampon, ou aussi la consommation/exécution réelle d’un segment ?
3. **Télémétrie de position et entrées** : fréquence, format et unités des retours de position XYZ et d’état des entrées (`IN1`–`IN5`).
4. **Comportement du tampon en pause (`Hold`)** : décélération, conservation ou vidage des segments déjà tamponnés lors d’une pause ou d’un abandon.
5. **Preuve d’immobilité** : existence d’un drapeau/message fiable attestant que la machine est réellement arrêtée.
6. **Surcharge d’avance (`Feed override`) & broche (`COM7`)** : mécanisme réel dans SB3 (s’il existe) et dialogue `SpindleControl` (`COM7` + `OUT1`/`OUT4`).

---

## 2. Outil recommandé sur Windows 7 Pro 64-bit : `USBPcap` seul (`USBPcapCMD.exe`)

> [!IMPORTANT]
> Les versions récentes de Wireshark 4.x ne supportent plus Windows 7.
> La méthode la plus propre, légère et réversible sur ce poste Windows 7 est d’installer **uniquement `USBPcap` v1.5.4.0** (pilote filtre passif open-source compatible Windows 7/8/10/11) et d’enregistrer les fichiers `.pcapng` avec `USBPcapCMD.exe`. L’analyse détaillée se fait ensuite hors ligne sur ton Mac.
>
> *(Si tu préfères une interface graphique sur le PC Windows, la dernière version officielle compatible Windows 7 64-bit est Wireshark `3.6.24` Win64 avec USBPcap inclus.)*

### Installation propre et réversible

1. Télécharger depuis le Mac le programme d’installation officiel :
   - **`USBPcapSetup-1.5.4.0.exe`** (dépôt officiel `https://github.com/desowin/usbpcap/releases/tag/1.5.4.0`).
2. Copier le dossier `docs/protocol/collecte-m2/` (avec `USBPcapSetup-1.5.4.0.exe` à côté sur la clé USB — ne pas commiter l’`.exe` dans Git) sur le Bureau du PC Windows 7.
3. Lancer `USBPcapSetup-1.5.4.0.exe` en administrateur :
   - Installer dans le dossier par défaut (`C:\Program Files\USBPcap\`).
   - Redémarrer le PC Windows si l’installeur le demande.
4. **Contrôle immédiat avant toute capture** : ouvrir SB3 `3.8.42`, vérifier que la ShopBot (`COM6`, fw `222`) répond normalement, puis **fermer SB3** avant la Capture 01.

### Repérer le bon concentrateur USB (`\\.\USBPcapX`)

1. Ouvrir une **Invite de commandes en tant qu’administrateur** (`cmd.exe`).
2. Lancer :
   ```bat
   "C:\Program Files\USBPcap\USBPcapCMD.exe"
   ```
3. `USBPcapCMD` affiche la liste numérotée des concentrateurs racine (`1: \\.\USBPcap1`, `2: \\.\USBPcap2`, etc.) avec les périphériques branchés dessous.
4. Repérer le numéro qui contient **`ShopBot Controller (COM6)`** (et noter si **`SpindleControl (COM7)`** est sur le même concentrateur ou un autre).
   - S’ils sont sur le même `USBPcapX`, **une seule commande capture les deux simultanément** !
   - S’ils sont sur deux concentrateurs distincts, noter les deux numéros (`USBPcapX` pour `COM6`, `USBPcapY` pour `COM7`) et capturer `COM7` lors de la séquence 06 (ou dans une seconde fenêtre `cmd` en parallèle).
5. Fermer ce premier listing (`Ctrl+C`).

Pour lancer une capture nommée proprement vers la clé USB ou le Bureau (`captures\`), utiliser :

```bat
"C:\Program Files\USBPcap\USBPcapCMD.exe" -d \\.\USBPcapX -o "C:\Users\salle111 2333\Desktop\collecte-m2\captures\01-ouverture-repos.pcapng" -A
```

- `-d \\.\USBPcapX` : numéro du concentrateur identifié ci-dessus.
- `-A` : capture tous les périphériques du concentrateur (évite de rater une reconnexion ou le second lien CP210x).
- Pour arrêter proprement la capture : appuyer sur **`Ctrl+C`** dans la fenêtre `cmd` (le fichier `.pcapng` est fermé proprement).

---

## 3. Consignes de sécurité avant de commencer

- **Broche éteinte** (interrupteur/clé de sécurité broche sur OFF pour les captures 01 à 05).
- **Aucune fraise montée** (ou tête dégagée haut au-dessus d’une table vide).
- **Portique positionné au centre de la table**, `Z` suffisamment haut pour avoir au moins `100 mm` de marge libre dans toutes les directions (`±X`, `±Y`, `±Z`).
- **Main proche de l’arrêt d’urgence physique (`E-Stop`)** pendant les captures 03 à 06.
- **Un fichier `.pcapng` par séquence** + horodatage dans [JOURNAL_CAPTURES_M2.md](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/collecte-m2/JOURNAL_CAPTURES_M2.md) : cela permet de relier à la seconde près chaque geste dans SB3 aux octets capturés.

---

## 4. Grille graduée des captures supervisées

### Séquence 01 — Ouverture SB3, handshake & repos (`01-ouverture-repos.pcapng`)
- **Précondition** : SB3 fermé, machine sous tension, broche OFF, immobile.
- **Gestes** :
  1. Démarrer la capture `01-ouverture-repos.pcapng`.
  2. Attendre 3 secondes, puis lancer **SB3 `3.8.42`** normalement.
  3. Laisser SB3 ouvert **20 secondes sans rien toucher**.
  4. Arrêter la capture (`Ctrl+C`).
- **Ce que cela révèle** : paramètres CP210x (`SET_BAUDRATE`, `SET_LINE_CTL`), séquence d’initialisation, lecture version firmware `222`, trames périodiques de repos (`polling`/`keep-alive`) et éventuelle initialisation de `COM7`.

### Séquence 02 — Lecture des entrées à l’arrêt (`02-entrees-statut.pcapng`)
- **Précondition** : SB3 ouvert, machine immobile, broche OFF.
- **Gestes** :
  1. Démarrer la capture `02-entrees-statut.pcapng`.
  2. Attendre 3 secondes au repos.
  3. Faire toucher la **platine Z sur la pince/broche** (à la main, sans aucun mouvement moteur) pendant ~2 secondes (`IN1` s’allume dans SB3), relâcher 3 secondes, recommencer une 2e fois.
  4. *(Facultatif, si sans danger)* Si un capteur de proximité X ou Y est facilement testable avec une pièce métallique à la main (machine immobile), ou si tu fais un appui/relâchement sur le bouton lié à `IN5` (le fil rouge repéré en `M1`), note l’heure exacte dans le journal !
  5. Attendre 3 secondes, arrêter la capture (`Ctrl+C`).
- **Ce que cela révèle** : encodage exact des bits d’entrées (`IN1`–`IN5`) dans les paquets d’état, et clarification du rôle du fil rouge sur `IN5`.

### Séquence 03 — Déplacements manuels courts en l’air (`03-jogs-air.pcapng`)
- **Précondition** : portique en zone dégagée (au moins `100 mm` libres partout), broche OFF. Noter la position `X, Y, Z` affichée par SB3 avant de commencer.
- **Gestes** (séparés par **3 secondes de pause immobile** entre chaque mouvement) :
  1. Démarrer la capture `03-jogs-air.pcapng`.
  2. Jog manuel en mode clavier/boutons SB3 :
     - **`+X`** sur environ `20–30 mm`, relâcher, attendre 3 s.
     - **`-X`** pour revenir (~`20–30 mm`), relâcher, attendre 3 s.
     - **`+Y`** sur environ `20–30 mm`, relâcher, attendre 3 s.
     - **`-Y`** pour revenir (~`20–30 mm`), relâcher, attendre 3 s.
     - **`+Z` (monter)** sur environ `10–15 mm`, relâcher, attendre 3 s.
     - **`-Z` (descendre)** sur environ `10–15 mm`, relâcher, attendre 3 s.
  3. Noter la position `X, Y, Z` finale affichée par SB3, arrêter la capture (`Ctrl+C`).
- **Ce que cela révèle** : format des commandes de jog, début/fin de mouvement, encodage des coordonnées et unités (pas vs pouces vs mm) pendant le déplacement.

### Séquence 04 — Exécution en l’air d’un petit `.sbp` témoin (`04-sbp-air-nominal.pcapng`)
- **Précondition** : placer le portique au centre de la table en zone libre, faire **Zero X, Zero Y, Zero Z en l’air** (à au moins `80 mm` au-dessus du martyr et `80 mm` sous le haut de course Z), **broche OFF**.
- **Fichier témoin fourni** : [`test-air-m2.sbp`](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/collecte-m2/test-air-m2.sbp)
  - Métrique (`VD, , , 1`), coordonnées absolues (`SA`), **aucune commande broche (`SO`)**.
  - Vitesses lentes (`MS, 15, 5` mm/s = `900 / 300 mm/min`, `JS, 25, 10` mm/s).
  - Monte à `Z = +20 mm`, décrit un petit carré `40 × 40 mm` à `Z = +10 mm`, trace un arc `CG` de rayon `20 mm`, fait une **`PAUSE 2`** (2 secondes), revient à `(0, 0, +20)`.
- **Gestes** :
  1. Démarrer la capture `04-sbp-air-nominal.pcapng`.
  2. Lancer `test-air-m2.sbp` depuis SB3 et le laisser aller jusqu’à la fin (`END`).
  3. Attendre 3 secondes après l’arrêt, arrêter la capture (`Ctrl+C`).
- **Ce que cela révèle** : format des commandes `M2`/`M3`/`J3`/`CG`, taille du tampon, cadence d’acquittement vs fin réelle des mouvements, comportement de `PAUSE 2`.

### Séquence 05 — Pause (`Hold`), reprise, abandon et avance (`05-pause-reprise-abandon.pcapng`)
- **Précondition** : même zéro en l’air qu’en Séquence 04, **broche OFF**.
- **Gestes** :
  1. Démarrer la capture `05-pause-reprise-abandon.pcapng`.
  2. Lancer `test-air-m2.sbp` dans SB3.
  3. Pendant le 2e côté du carré (`Y → 40`), déclencher **Pause / Barre Espace** dans SB3.
  4. Laisser en pause **5 secondes** sans rien toucher (noter la position affichée en pause).
  5. Cliquer **Resume / Reprendre** dans SB3.
  6. Pendant le 3e ou 4e côté, déclencher **Pause / Barre Espace**, attendre 3 secondes, puis cliquer **Quit / Abandonner** le fichier.
  7. *(Facultatif — fichier séparé `05b-feed-override.pcapng`)* : si SB3 `3.8.42` te propose un réglage d’avance en direct pendant un job (ex. raccourci ou slider de vitesse), fais une capture dédiée en relançant `test-air-m2.sbp` et en baissant/remontant la vitesse. Sinon, note simplement dans le journal « pas de variation d’avance live dans SB3 ».
  8. Arrêter la capture (`Ctrl+C`).
- **Ce que cela révèle** : **le point le plus critique pour FabSBP** — comment SB3 met en pause, si le contrôleur vide ou garde son tampon, si un drapeau « réellement arrêté » existe, et comment la reprise/abandon sont envoyés.

### Séquence 06 *(optionnelle)* — `SpindleControl` (`06-spindle-com7.pcapng`)
- **Précondition** : **sans fraise montée**, zone dégagée, clé/interlock broche armé. Si tu préfères éviter de faire tourner la broche en `M2`, cette séquence est **facultative** et peut être reportée plus tard.
- **Gestes** :
  1. Démarrer la capture `06-spindle-com7.pcapng` sur le concentrateur de `COM7` (et si différent de `COM6`, capturer aussi `COM6` en `06b-spindle-com6.pcapng` pour voir `SO,1,1` et `SO,4,1`).
  2. Dans SB3, démarrer la broche à `10 000 tr/min` (`TR, 10000` / bouton broche), attendre 5 s.
  3. Changer la vitesse à `12 000 tr/min`, attendre 5 s.
  4. Arrêter la broche, attendre 5 s, arrêter la capture (`Ctrl+C`).

---

## 5. Remise en état propre du poste Windows 7

Une fois les fichiers `.pcapng` copiés sur la clé USB (et rapatriés dans `docs/protocol/collecte-m2/captures/` sur ton Mac — dossier ignoré par Git) :

1. Vérifier qu’aucune fenêtre `USBPcapCMD.exe` ne tourne encore.
2. *(Recommandé si tu ne prévois pas de 2e passe immédiate)* Désinstaller `USBPcap` via **Panneau de configuration → Programmes et fonctionnalités → USBPcap** puis redémarrer Windows 7.
3. Lancer **SB3 `3.8.42`** et confirmer que le contrôleur (`COM6`, fw `222`) se connecte nominalement sans erreur, puis cocher le contrôle final dans [JOURNAL_CAPTURES_M2.md](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/collecte-m2/JOURNAL_CAPTURES_M2.md).

---

## 6. Règles d’analyse hors ligne (sur Mac)

- Tous les fichiers `.pcapng` bruts restent **hors Git** (bloqués par `.gitignore`).
- L’analyse s’effectue exclusivement hors ligne sur ton Mac (Wireshark / `tshark` / décodeur Python ou Rust lecture seule ; **ne jamais exécuter un script généré par `usb-rea` sur le matériel**).
- Les résultats vérifiés et extraits annotés (sans donnée sensible) alimenteront `docs/protocol/V2XX_WIRE_FORMAT.md` avec niveaux de preuve `CONFIRMED` / `STRONGLY_INFERRED` / `HYPOTHESIS` / `UNKNOWN`.
