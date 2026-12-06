# Protocole d’essai atelier — `M15` (`R-019`) : Intégration broche HSD & sorties

> **Date** : 2026-12-06  
> **Jalon** : `M15` / `R-019`  
> **Porte d’entrée obligatoire** :  
> - **Phase 0 (`LEVEL 2` lecture seule)** : exécutable dès maintenant sans risque (**clé broche `OFF`**, zéro écriture, zéro mouvement).  
> - **Phases 1 à 4 (`LEVEL 7 — SPINDLE & OUTPUTS`)** : **VERROUILLÉES** jusqu’à validation explicite de `M14` (`R-018`) **et** accord explicite de l’opérateur pour ouvrir `LEVEL 7`.

---

## Phase 0 — Cartographie lecture seule des registres VFD (`LEVEL 2`, exécutable dès maintenant)

**Objectif** : identifier en lecture seule (`FC 0x03` uniquement) quels registres Modbus du variateur `SpindleControl` (`COM7`, esclave `0x01`, `9 600 bps 8N1`) exposent l’état `RUN`, la fréquence/vitesse réelle, le **courant / la charge moteur** et les codes de défaut VFD.

### Préconditions Phase 0
- [ ] **Clé de sécurité broche sur `OFF`**, aucune fraise montée.
- [ ] **SB3 et Spindle Control fermés** sur le PC Windows ; câble USB **`SpindleControl` (`COM7`)** branché sur le Mac.

### Commande Phase 0 (`LEVEL 2` strictement lecture seule)
```sh
cargo run -p fabsbp-cli -- probe spindle-scan --live-read-only
```
*(Pour explorer une autre plage hexadécimale si besoin, ex. `--range 0x0000..=0x001F` ou `--range 0x2100..=0x210F`.)*

### Relevés attendus (à consigner dans `DEVLOG.md`)
- [ ] `reg 0x0023` renvoie la consigne RPM actuelle (`CONFIRMED`, ex. `12000`).
- [ ] Noter tous les registres qui renvoient une `VALEUR` (sans exception Modbus `0x02`) et leurs valeurs au repos.
- [ ] *(Facultatif en Phase 2 sous `LEVEL 7`)* : relancer exactement le même `spindle-scan --live-read-only` broche en rotation à vide (`10 000` puis `12 000 tr/min`) pour identifier de manière `CONFIRMED` :
  - le registre de **fréquence / vitesse réelle de sortie** (`0` au repos → non nul en rotation),
  - le registre de **courant de sortie / charge moteur** (`0` au repos → courant à vide en rotation),
  - le registre d’**état `RUN` / défaut VFD**.

---

## Phases 1 à 4 — Qualification broche HSD & sorties (`LEVEL 7`, après validation `M14` + accord explicite)

### Préconditions de sécurité obligatoires (`LEVEL 7`)
- [ ] `M14` (`R-018`) livré et validé.
- [ ] **Aucune fraise montée** (écrou/pince serré ou nez de broche nu, **aucune clé de serrage ni platine Z** à proximité).
- [ ] **Lunettes de protection et casque antibruit portés**.
- [ ] **Bouton d’arrêt d’urgence rouge (`IN4`)** à portée immédiate de la main.
- [ ] **Deux câbles USB** (`ShopBot Controller` + `SpindleControl`) branchés sur le Mac.

### Phase 1 — Garde `COM7` et détection « clé broche restée sur `OFF` »
1. Laisser volontairement la **clé broche sur `OFF`**.
2. Vérifier le refus de démarrage si `COM7` est débranché ou si une consigne sort de `[min_rpm..=max_rpm]` du profil.
3. Rebrancher `COM7`, commander `10 000 tr/min` + `OUT1` (clé toujours sur `OFF`) :
   - [ ] Si le variateur expose un registre de vitesse/fréquence réelle : vérifier que FabSBP détecte **`0 tr/min` après `C6`** et bloque tout mouvement avec l’alerte « clé de sécurité broche sur OFF ou défaut variateur ».
   - [ ] Couper `OUT1` (`ST50[49] == 0x00`).

### Phase 2 — Allumage supervisé, variation RPM et ligne de base courant/charge à vide
1. Armer la **clé broche sur `ON`**.
2. Utiliser le bouton manuel **Broche** (après validation de la fenêtre de confirmation) à `10 000 tr/min` :
   - [ ] Confirmer la vitesse sur `COM7` (`0x0023`), sur l’afficheur VFD et à l’oreille.
   - [ ] Relever `ST50[49]` (`OUT1`/`OUT4` conformes) et le **courant / charge à vide à `10 000 tr/min`**.
3. Passer à `12 000 tr/min` :
   - [ ] Confirmer la variation réelle sur l’afficheur VFD et à l’oreille, et relever le **courant / charge à vide à `12 000 tr/min`**.
4. Cliquer sur **Broche** (coupure immédiate sans modale) :
   - [ ] `OUT1`/`OUT4` retombent immédiatement à `0x00`, décélération propre jusqu’à l’arrêt complet.

### Phase 3 — Coupure immédiate sur `Pause`, `Stop` et `IN4` (en essai en l’air)
1. Lancer un fichier `.sbp` court en l’air (`Z0` haut, **sans fraise**) avec broche active (`spindle_warmup_s` vérifié avant tout mouvement).
2. Tester successivement **Pause**, **Stop**, puis **bouton rouge `IN4`** :
   - [ ] `OUT1`/`OUT4` passent immédiatement à `0x00` dans `ST50[49]` sur chacun des 3 événements.

### Phase 4 — Aspiration (`OUT5`–`OUT12`, optionnelle selon câblage) & retour Windows SB3
- [ ] Si le relais aspiration est câblé sur l’armoire : valider ON/OFF indépendant et mise à jour de `workshop.dust_extraction.output_pin` en `confirmed`. Sinon, documenter explicitement « non câblée / non qualifiée » sans bloquer `M16`.
- [ ] Rebrancher les deux câbles USB sur le PC Windows 7, ouvrir SB3 et Spindle Control, confirmer le fonctionnement nominal.
