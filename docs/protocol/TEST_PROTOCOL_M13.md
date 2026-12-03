# Protocole d’essai matériel M13 — Exécution automatique à vide (`LEVEL 6`)

> **Statut** : **VALIDÉ SUR MATÉRIEL RÉEL (`2026-12-03`)**  
> **Jalon** : `M13` (`R-017`) — Exécution automatique sans découpe (`LEVEL 6 — AUTOMATED NON-CUTTING JOB`)  
> **Machine cible** : ShopBot PRS (`PRSS052016I2SCB04414`, plateau `600 × 1200 × 152,4 mm`, V2xx `fw=222`, CP210x `0x10C4:0x83C4`)  
> **Autorité matérielle** : `LEVEL 6` — exécution complète de fichiers `.sbp` compilés, **broche strictement OFF**, **sorties `0xF0` strictement inhibées (`OUT == 0x00` en permanence)**, **aucun usinage réel**.

---

## 1. Prérequis physiques obligatoires avant tout lancement

Ne déverrouiller `LEVEL 6` dans l’interface qu’après vérification physique par l’opérateur :

- [ ] **Clé / sélecteur broche sur OFF** (alimentation broche coupée physiquement).
- [ ] **Aucune fraise montée** dans le porte-pince (pince vide ou écrou seul).
- [ ] **Plateau totalement dégagé** sur toute la zone de travail prévue.
- [ ] **Bouton d’arrêt d’urgence rouge (`IN4`)** à portée immédiate de la main.
- [ ] **Référencement XY (`IN2`/`IN3`)** réalisé (ou `X0/Y0` posé en zone centrale dégagée avec marge >= 150 mm).
- [ ] **Zéro `Z0` posé HAUT EN L’AIR** (au moins **60 mm au-dessus du plateau**, afin que tout plongeon négatif d’un fichier `.sbp` réel comme `trophee.sbp` ou `contour-1.sbp` reste largement dans le vide).
- [ ] Vérifier dans l’interface que **`OUT = 0x00`** (aucune sortie numérique ni Modbus broche activée).

---

## 2. Essai 1 — Trajectoire synthétique complète dans le vide (`test-air-m2.sbp`)

Fichier : `tests/fixtures/sbp/atelier/test-air-m2.sbp` (carré `40 × 40 mm` + demi-cercle `CG` + `PAUSE 2`, `Z` dans `[10, 20] mm`).

1. Ouvrir FabSBP (`npm run tauri dev`), connecter la ShopBot (**`V2xx LIVE · L5`**).
2. Faire le référencement XY (ou placer `X0`/`Y0` dans une zone dégagée) et poser **`Z0 manuel` haut en l’air** (`>= 60 mm` au-dessus du plateau).
3. Dans le menu `V2xx` en haut à droite, cliquer sur **`Déverrouiller Exécution à vide (LEVEL 6)`** → le badge passe à **`V2xx LIVE · L6`**.
4. Sélectionner **`test-air-m2.sbp`** dans la barre de fichiers (en haut) et cliquer sur **`Démarrer`**.
5. Vérifier pendant l’exécution :
   - [ ] Déplacement fluide sur les 4 segments linéaires du carré `40 × 40 mm` sans saccade.
   - [ ] Arc `CG` (demi-cercle `R = 20 mm`) fluide et régulier.
   - [ ] **Surcharge d’avance (`Feed override`)** : tester `-10 %` (ex. `60 %`) puis `+10 %` (ex. `120 %`) → variation réelle et fluide de la vitesse d’avance en cours de programme, ETA recalculée en direct.
   - [ ] **`Pause` en cours de trajectoire** : arrêt contrôlé (`0x78`), relevage automatique à `Z sécurité`, statut `HOLD` et position figée.
   - [ ] **`Reprendre`** : retour exact à la position de pause (`XY` puis plongeon `Z`) et poursuite jusqu’à la fin sans dérive.
   - [ ] **Position finale** : retour à `(0, 0, 20.00) mm` (`±0 pas`).
   - [ ] **Journal NDJSON** (`/tmp/fabsbp-m13-live-*.ndjson`) écrit sans erreur et **`OUT == 0x00`** pendant 100 % du cycle.

---

## 3. Essai 2 — Fichier réel d’atelier dans le vide + inhibition des sorties + Abandon (`Stop`)

Fichier : `trophee.sbp` (ou `contour-1.sbp`) avec **`Z0` posé haut en l’air** (`>= 60 mm` au-dessus du plateau).

1. Charger **`trophee.sbp`** (contient des ordres `C6` / `TR` / `SO`).
2. Vérifier que le pré-vol accepte le départ à vide et lancer **`Démarrer`**.
3. Vérifier :
   - [ ] Tous les ordres broche / sorties (`C6`, `TR`, `SO`) sont **strictement inhibés** (`OUT == 0x00`), avec compteur de sorties inhibées affiché dans la barre supérieure et journalisé dans le NDJSON.
   - [ ] Progression calculée sur le plan d’exécution (jamais sur le numéro de ligne) et curseur temps réel sur le canevas 2D/3D synchronisés.
   - [ ] Appuyer sur **`Stop / Abandon`** en plein mouvement : arrêt contrôlé `0x78` immédiat, relevage à `Z sécurité`, désarmement `0xC0`, retour propre à l’état prêt, **`OUT == 0x00`**.

---

## 4. Clôture et retour nominal ShopBot3

- [ ] Déconnecter proprement la ShopBot depuis le bouton `V2xx` (`IFC_ENABLE = 0`).
- [ ] En fin de séance atelier, confirmer la reprise nominale sous ShopBot3 (Windows) si la machine est rebasculée sur son poste habituel.

---

## 5. Résultats observés (séance atelier du `2026-12-03`)

- **Date / Opérateur** : `2026-12-03`, essai supervisé en direct sur ShopBot PRS (`PRSS052016I2SCB04414`, `fw=222`) depuis l’app bureau macOS.
- **Essai 1 (`test-air-m2.sbp`, carré 40 × 40 mm + arc `CG`, `Feed override`, `Pause/Reprendre`)** : **PASS** — trajectoire complète exécutée sans erreur, `OUT == 0x00`.
- **Essai 2 (`trophee.sbp`, rainure + cercle tessellé en 60 cordes `M3`, inhibition `C6`/`TR`/`SO`, vue 3D live, `Stop/Abandon`)** : **PASS** après 3 corrections terrain intégrées et vérifiées :
  1. Chaînage continu look-ahead des segments `M3` à angle doux (`encode_continuous_polyline`) éliminant les arrêts entre cordes du cercle ;
  2. Décodage cumulatif multi-blocs préservant la direction `0x40` (correction du retour `-X` sur la rainure) + rafraîchissement live `12,5 Hz` + lissage 60 FPS du cône 3D (`ToolpathViewport3D.svelte`) ;
  3. Interpolation sous-pas matérielle V2xx `0x03 <phase>` / `0x05 <phase>` (`sub_byte ∈ 0x04..=0xFE`) + rampes pas-à-pas lissées comme SB3 (comparaison audio confirmée avec `video-sb3.mp4` vs `video-fabsbp.mp4` : signature acoustique identique, résonance mi-bande `200–270 Hz` / `600–720 Hz` inhérente aux pas-à-pas à vide, légèrement améliorée par l’interpolation sous-pas).
- **Vérification `OUT == 0x00` & journal NDJSON** : **PASS** (`0` écriture `0xF0`, sorties `C6`/`TR`/`SO` comptabilisées comme inhibées).
- **Décision M13 (`R-017`)** : **VALIDÉ PAR L’OPÉRATEUR (`livree`)**.
