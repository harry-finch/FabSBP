# Fiche matérielle — ShopBot PRS Standard (relevé `M1`)

> **Statut : complétée sur preuves terrain le 1er décembre 2026 (`M1` / [R-002](../../roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)).**
> **Autorité matérielle : `LEVEL 0 — OFFLINE / PASSIVE ONLY`.**
> Note historique : le fichier conserve son nom `SHOPBOT_2011.md` issu du cadrage initial ; les relevés confirment un boîtier **ShopBot PRS Standard fabriqué en mai 2016** (`PRSS052016I2SCB04414`) sur un plateau utile mesuré à **`600 × 1200 mm`** (X × Y).

## 1. Identification machine, armoire et motorisation

| Champ | Valeur relevée | Source | Confiance |
| --- | --- | --- | --- |
| Modèle de machine | **ShopBot PRS Standard** (`PRSS` = PRS Standard, 05/2016 ; plateau utile `600 × 1200 mm`) | Étiquette boîtier (`PRSS052016I2SCB04414`), moteurs VEXTA, mesure opérateur | `CONFIRMED` |
| Numéro de série boîtier | `PRSS052016I2SCB04414` (affiché `PRSS052016I2S` dans SB3) | Photo PCB + relevé SB3 (`FICHE_RELEVE_ATELIER.md`) | `CONFIRMED` |
| Carte contrôleur / interface | **ShopBot Tools, Inc. `P/N 00249`** (Copyright 2009) | Photo PCB (`PXL_20261201_105930247.jpg`) | `CONFIRMED` |
| Firmware contrôleur | **`222`** (génération V2xx / V222) | Fenêtre SB3 (sans requête custom) | `CONFIRMED` |
| Moteurs pas-à-pas | **Oriental Motor VEXTA 2-PHASE `A7328-9412KTG`** (`0.5°/STEP`, réducteur `SB296-2TH3.6`, `0.95 Ω`) | Photo moteur (`PXL_20261201_105737434.jpg`) | `CONFIRMED` |
| Résolutions pas/mm (`VU` `shopbot.ini`) | `X = 72.183661` · `Y = 72.183661` · `Z = 90.229567` pas/mm | `C:\ProgramData\ShopBot\ShopBot 3\shopbot.ini` | `CONFIRMED` |
| Course utile physique du plateau | **`X = 600 mm` · `Y = 1200 mm` · `Z = 152.4 mm`** *(attention : `shopbot.ini` `VP` contenait la valeur générique `96" × 48"` = `2438.4 × 1219.2 mm` ; la mesure opérateur prévaut et concorde avec `tr9.sbp` X=567 mm et `contour-1.sbp` Y=750 mm)* | Mesure opérateur atelier (`2026-12-01`) + `shopbot.ini` `VP` Z | `CONFIRMED` |
| Limites logicielles (`VL` `shopbot.ini`) | `shopbot.ini` déclarait `X ∈ [-12.7, 2451.1]` · `Y ∈ [-12.7, 1231.9]` · `Z ∈ [-50.8, 203.2]` mm ; à borner sur le plateau réel **`X ≤ 600 mm` / `Y ≤ 1200 mm`** dans FabSBP | `shopbot.ini` (`VL`) + correction plateau opérateur | `CONFIRMED` |
| Vitesses rapides / avance (`VS` `shopbot.ini`) | Rapides `jog_xy = 152.4 mm/s` (**9144 mm/min**), `jog_z = 76.2 mm/s` (**4572 mm/min**) ; avance défaut `13.3 mm/s` (`798 mm/min`) ; fichiers VCarve jusqu’à `MS, 99.6, 29.9` (`5976` / `1794 mm/min`) | `shopbot.ini` (`VS`) et `Contour 1.sbp` | `CONFIRMED` |
| Alimentation & puissance armoire | Sectionneur 230 VAC, contacteur **`AEG LS7K 01E`**, transfo torique **`AnTek AN-5445`**, fusibles `63V DC 10A`, `24V DC 2A`, `5V DC 1A` | Photo armoire (`PXL_20261201_105934675.jpg`) | `CONFIRMED` |

## 2. Interface USB et postes hôtes (découverte clé : Silicon Labs CP210x, 2 câbles USB)

| Champ | Valeur relevée | Source | Confiance |
| --- | --- | --- | --- |
| Poste Windows de référence | **Windows 7 Professionnel 64 bits** (`6.1.7601`), PowerShell 2.0 | `01-systeme-et-usb.txt` | `CONFIRMED` |
| Version SB3 installée | **ShopBot 3 `3.8.42`** (`Sb3.exe` `FileVersion=3.08.0042`) | `02-inventaire-sb3.txt` + `FICHE_RELEVE_ATELIER.md` | `CONFIRMED` |
| Puce USB / identifiants | **Silicon Labs CP210x** (et **non** FTDI) : **`VID_10C4` / `PID_83C4`** (`4292` / `33732` décimal) | `01-systeme-et-usb.txt`, `01_SBbus.inf`, `resultat-macos-usb.txt` | `CONFIRMED` |
| Pilotes Windows | **`slabbus.sys` / `slabser.sys` v4.40.1.0** (`2007-02-22`, MCCI / Silicon Labs rebadgé `ShopBot Tools,Inc`) | `01-systeme-et-usb.txt`, `01_SBbus.inf`, `02_SBw2k.inf` | `CONFIRMED` |
| Liaison USB #1 (Mouvements & E/S) | **`ShopBot Controller (COM6)`** · `USB\VID_10C4&PID_83C4&MI_00\SHOPBOTCONTROLLER0000000000000000001_00` | `01-systeme-et-usb.txt` + SB3 (`Port Number: 6`) | `CONFIRMED` |
| Liaison USB #2 (Broche VFD) | **`ShopBot Controller (COM7)`** · `USB\VID_10C4&PID_83C4&MI_00\SPINDLECONTROL0000000000000000000001_00` (`USB Product Name = "SpindleControl"`) | `01-systeme-et-usb.txt` + `resultat-macos-usb.txt` | `CONFIRMED` |
| Énumération USB passive macOS (`26.5.2 arm64`) | Visible nativement dans `ioreg` (`Silicon Labs`, `0x10C4:0x83C4`), **aucun `/dev/cu.usbserial-*` créé automatiquement** à cause du PID personnalisé `0x83C4` | `resultat-macos-usb.txt` | `CONFIRMED` |
| Retour nominal Windows SB3 | Câble rebranché sur Windows 7, SB3 lancé et contrôleur reconnu sans erreur | `FICHE_RELEVE_ATELIER.md` | `CONFIRMED` |

## 3. Broche, capteurs et câblage E/S

| Équipement | Détail relevé | Broche / E/S PCB & SB3 | Confiance |
| --- | --- | --- | --- |
| Électrobroche VFD | **HSD `AT/MT 1073-070`** (`Y142300095`, `220 V ±10%`, `300 Hz`, **`18000 tr/min`**, **`1.7 kW`**, `7.5 A`, 2 pôles, refroidissement air, `IP50`, `S6`) | Marche/arrêt : **`OUTPUT 1`** (`SO,1,1` / `SO,1,0` dans `MTCon.sbp`/`MTCoff.sbp`, bornier `SPINDLE 1`) + liaison USB **`SpindleControl (COM7)`** (commande `TR` à observer en `M2`) | `CONFIRMED` (plaque + `MTCon.sbp`) / `STRONGLY_INFERRED` (`COM7` pour `TR`) |
| Sortie auxiliaire `OUT4` | Activée à l’allumage broche (`SO,4,1` dans `MTCon.sbp`) et configurée `SO, 4, -1` dans `shopbot.ini` | **`OUTPUT 4`** câblée sur bornier `OUTPUTS 1..4` (rôle physique exact à confirmer en `M2` / visuellement) | `CONFIRMED` (câblage + macro) / `UNKNOWN` (rôle exact) |
| Platine de palpage Z | Épaisseur **`3.2 mm`** (`&my_ZzeroThickness = 3.2`, confirmée par l’utilisateur après mesure mécanique) | **`INPUT 1` (`1/ZZ`)** (`&my_ZzeroInput = 1`, fil câblé sur photo PCB) | `CONFIRMED` |
| Fin de course / proximité X | Capteur inductif **Normalement Fermé (NC)** (`VN` = `2` dans `shopbot.ini`, `&my_hasProx = 1`) | **`INPUT 2` (`2/PX`)** (câblé sur photo PCB) | `CONFIRMED` |
| Fin de course / proximité Y | Capteur inductif **Normalement Fermé (NC)** (`VN` = `2` dans `shopbot.ini`, `&my_hasProx = 1`) | **`INPUT 3` (`3/PY`)** (câblé sur photo PCB) | `CONFIRMED` |
| Capteur haut Z | **Absent** (`&my_hasZProx = 0` dans `my_variables.sbc`) | Aucun capteur d’origine haut sur Z | `CONFIRMED` |
| Arrêt d’urgence (E-Stop / Stop) | Câblé sur la carte + contacteur de puissance `AEG LS7K 01E` | **`INPUT 4` (`4/ST`)** (câblé sur photo PCB) | `CONFIRMED` |
| Entrée 5 (`IN5`) | Fil rouge présent sur la borne `5` (`INPUTS 5..8`) | **`INPUT 5`** (probablement bouton Reset/sécurité coffret, à confirmer en `M2`) | `HYPOTHESIS` |
| Aspiration des copeaux | Non encore câblée (asservissement prévu prochainement ; bornes `OUTPUTS 5..12` et `INPUTS 6..12` libres) | À attribuer lors du câblage physique | `CONFIRMED` (non câblée) |

## 4. Configuration SB3, macros et corpus `.sbp`

- Configuration active : `C:\ProgramData\ShopBot\ShopBot 3\shopbot.ini` (dernière sauvegarde le `2026-11-25`, unités métriques `&my_units = 1`, `VD` métrique).
- Macros actives : `C:\SbParts\Custom\my_variables.sbc`, `Custom2.sbc` (`Zzero.sbp`), `Custom3.sbc` (`XYzero.sbp`), `Custom6.sbc` (`MTCon.sbp`), `Custom7.sbc` (`MTCoff.sbp`), `Custom9.sbc` (`MTC.sbp`), `Custom90.sbc` (`My_variables.sbc`).
- Corpus réel de l’atelier (VCarve / PartWorks) archivé dans [tests/fixtures/sbp/atelier/](../../tests/fixtures/sbp/README.md) : `contour-1.sbp` (124 lignes), `tr9.sbp` (2976 lignes, arcs `CG`), `trophee.sbp` (700 lignes).
