# Protocole d’essai matériel `M12.2` (`R-026`) — Qualification capteurs, référencement XY et double palpage Z

> **Autorité matérielle maximale :** `LEVEL 5 — MANUAL MOTION` (`OUT == 0x00`, broche `OFF`, aucune coupe matière).
> **Objectif :** qualifier en direct chaque capteur (`IN1`, `IN2`, `IN3`), puis exécuter un cycle de référencement machine XY double passe (`C3` natif) et un cycle de double palpage Z motorisé sur platine `3,2 mm` (`C2` natif) avec arrêt matériel `0x40` et contrôle de répétabilité `< 0,2 mm`.

---

## 1. Pré-test capteurs sans mouvement (obligatoire avant tout cycle)

1. Connecter l’application bureau macOS en mode **`V2xx LIVE · L5`** (clé broche `OFF`, Stop rouge à portée).
2. Observer la bande capteurs temps réel dans le panneau **Zéros & Références** :
   - **`IN1 Z`** : doit afficher **`Libre`** au repos. Toucher la platine Z contre la pince/fraise → vérifier le passage immédiat à **`CONTACT`** (et retour à **`Libre`** au relâchement).
   - **`IN2 X`** et **`IN3 Y`** : doivent afficher **`Libre`** quand le portique est dégagé des butées. *(Optionnel : approcher une pièce métallique d’un capteur inductif pour vérifier le passage à `ACTIF`, et vérifier que le bouton `Référencer XY` se grise immédiatement tant qu’un capteur est actif.)*
   - **`IN4`** : doit afficher **`OK`**.
3. Vérifier le blocage *fail-closed* : maintenir la platine Z en contact (`IN1 CONTACT`) et vérifier que le bouton **`Palper Z`** est désactivé avant tout départ.

---

## 2. Cycle de référencement machine XY (`C3` natif sur `IN2` / `IN3`)

1. Vérifier que l’axe **Z est suffisamment haut** (dégagé de toute bride ou pièce) et que le portique est libre vers `-X` et `-Y`.
2. Cliquer **`Référencer XY`** (garder la main près du Stop rouge) :
   - **Axe X (`IN2`)** : approche `-X` (`35 mm/s`, arrêt matériel immédiat `0x40` sur `IN2`) → écriture offset `-94 pas` (`-1,30 mm`) → recul `+25,4 mm` → approche lente (`8 mm/s`) → vérification répétabilité (`<= 0,10 mm`) → retour à `X = 0,00 mm`.
   - **Axe Y (`IN3`)** : approche `-Y` (`35 mm/s`, arrêt matériel immédiat `0x40` sur `IN3`) → écriture offset `-72 pas` (`-1,00 mm`) → recul `+25,4 mm` → approche lente (`8 mm/s`) → vérification répétabilité (`<= 0,10 mm`) → retour à `Y = 0,00 mm`.
3. Vérifier que `MachineState` passe à `XY Référencé` (X et Y uniquement, jamais Z), que `Machine X = 0,00 mm` et `Machine Y = 0,00 mm`, et que les butées logicielles `[0, 600] × [0, 1200] mm` bloquent désormais tout dépassement.

---

## 3. Cycle de double palpage Z sur platine `3,2 mm` (`C2` natif sur `IN1`)

1. Monter une fraise (ou une pige cylindrique) **broche coupée**, fixer la pince crocodile sur le porte-outil et poser la platine `3,2 mm` bien à plat sur la surface choisie (**`Dessus du brut`** ou **`Plateau / martyr`**).
2. Faire un **pré-test tactile** rapide : soulever la platine contre la fraise et confirmer que **`IN1 Z`** passe à **`CONTACT`** puis revient à **`Libre`** en la reposant.
3. Sélectionner la surface dans l’interface (`Dessus du brut` ou `Plateau / martyr`) puis cliquer **`Palper Z`** :
   - **Touche 1** (`128 B`, `5,0 mm/s`, arrêt matériel `0x40` sur `IN1` actif bas) → écriture `Z = 3,20 mm` (`289 pas`) → dégagement `+12 mm`.
   - **Touche 2** (`128 B`, `3,5 mm/s`) → contrôle automatique de répétabilité **`écart < 0,20 mm`** (refus immédiat sinon) → écriture `Z = 3,20 mm` → remontée dégagement **`SafeZ = 25,40 mm`**.
4. Vérifier :
   - Affichage de l’alerte **`Retirez la platine Z et la pince !`** avec l’écart mesuré (`< 0,20 mm`),
   - **`X0` et `Y0` strictement inchangés**,
   - **`Work Z = 25,40 mm`** (vérifiable au réglet / à la cale au-dessus de la surface palpée après retrait de la platine !).

---

## 4. Critères d’acceptation `M12.2` (`R-026`) — Validés en direct le `2026-12-03`

- [x] Refus avant mouvement si `IN1` est déjà en contact ou si `IN2`/`IN3` est déjà actif.
- [x] Référencement XY complet sur la ShopBot PRS (`IN2`/`IN3` double passe) et `homed_axes = (X=Trusted, Y=Trusted, Z=Unknown)`.
- [x] Double palpage Z sur platine `3,2 mm` avec arrêt instantané sur `IN1`, répétabilité `< 0,20 mm`, hauteur Z vérifiée (sans plongée plateau après correction de l’ancrage `Z0` sur `0x81`) et conservation de `X0`/`Y0`.
- [x] `OUT == 0x00` vérifié en continu ; retour nominal Windows SB3 à confirmer en fin de séance atelier.
