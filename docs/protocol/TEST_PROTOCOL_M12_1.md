# Protocole d’essai matériel `M12.1` (`R-016`) — Déplacements manuels et zéros manuels depuis l’app macOS

> **Autorité matérielle maximale :** `LEVEL 5 — MANUAL MOTION` (uniquement après validation de `M11` et accord explicite opérateur).
> **Interdictions absolues en `M12.1` :**
> - **Zéro commande de sortie `0xF0` / broche** (`OUT == 0x00` vérifié à la connexion et en continu sur `ST50`).
> - **Zéro référencement XY motorisé et zéro palpage Z motorisé** (verrouillés jusqu’à `M12.2` / `R-026`).
> - **Zéro exécution automatique de fichier `.sbp`** (verrouillée jusqu’à `M13` / `R-017`).

---

## 1. Pré-contrôle sécurité opérateur avant connexion `LEVEL 5`

1. **Clé broche strictement sur `OFF`** et **aucune fraise** dans le porte-outil.
2. **Armoire moteurs sous tension** (Stop rouge relâché, `IN4 = 0`), portique et axe Z **dégagés au milieu du plateau**.
3. **Bouton d’arrêt d’urgence physique à portée de la main**.
4. Démarrer l’application bureau macOS (`fabsbp-daemon` fraîchement compilé + fenêtre Tauri v2) — l’application démarre **toujours en Simulation** par défaut.
5. Cliquer sur **`V2xx USB prêt`** dans la barre supérieure → vérifier le rappel sécurité → cliquer **`Connecter la ShopBot (LEVEL 5)`**. Vérifier que la pastille passe à **`V2xx LIVE · L5`**, que les positions `ST50` s’affichent en temps réel et que **`OUT = 0x00`**.

---

## 2. Séquence d’essai atelier `M12.1`

### Étape A — Jogging incrémental (`0,1 / 1 / 10 / 50 mm`, vitesse `10 mm/s` puis `20 mm/s`)
1. Tester `+1 mm` / `-1 mm` et `+10 mm` / `-10 mm` sur **X**, **Y** et **Z** (**`+Z` montée d’abord !**).
2. Vérifier la douceur de la rampe d’accélération/décélération, l’exactitude des coordonnées `ST50` affichées à l’écran et `OUT = 0x00`.

### Étape B — Jogging continu (souris + clavier) et arrêt immédiat (`0x78`)
1. Passer le sélecteur sur **`Continu`** à **`10 mm/s`**.
2. Maintenir **`+X`** à la souris puis relâcher : vérifier la fluidité et l’arrêt propre immédiat (`< 150 ms`).
3. Maintenir **`←` / `→` / `↑` / `↓`** au clavier :
   - Tester le relâchement normal,
   - Tester la **perte de focus fenêtre (`Cmd+Tab` ou clic hors fenêtre)** pendant le maintien : vérifier l’arrêt immédiat (`WindowBlurStopJog` → `0x78`),
   - Tester le bouton **`Stop`** en cours de mouvement.

### Étape C — `GoToCoordinates` avec `SafeZ`
1. Ouvrir **Aller à (X, Y, Z)** en repère Travail, cocher **`Remonter Z sécu d’abord`**, saisir par exemple `(X=+20, Y=+20, Z=+10)` puis valider.
2. Vérifier : montée Z d’abord si nécessaire, puis déplacement XY fluide, puis Z final, et position `ST50` exacte.
3. Tester une cible volontairement hors enveloppe (ex. `X = 700 mm`) : vérifier le **refus avant tout mouvement**.

### Étape D — Pose manuelle séparée de `X0`, `Y0` et `Z0` (et chargement `.sbp` neutre)
1. Cliquer **`Définir X0`** : vérifier que seul `Work X` passe à `0,00 mm` sans bouger le portique ni altérer `Y0` ou `Z0`.
2. Cliquer **`Définir Y0`** : vérifier que seul `Work Y` passe à `0,00 mm` sans altérer `X0` ou `Z0`.
3. Choisir **`Dessus du brut`** puis **`Définir Z0 (manuel)`**, puis basculer sur **`Plateau / martyr`** : vérifier la mise à jour de la confiance Z uniquement.
4. Charger un fichier `.sbp` (ex. `tr9.sbp`) : vérifier **zéro mouvement** et **zéro altération** de `X0`, `Y0`, `Z0`, et vérifier que le bouton **`Démarrer`** reste bloqué (`LEVEL 5`).

### Étape E — Déconnexion propre & retour nominal Windows SB3
1. Cliquer **`V2xx LIVE · L5` → `Déconnecter V2xx`** (`IFC_ENABLE = 0` propre).
2. Rebrancher les câbles USB sur le PC Windows et confirmer le retour nominal de ShopBot 3 (`SB3`).

---

## 3. Critères d’acceptation `M12.1` (`R-016`) — Validés en direct le `2026-12-03`

- [x] Connexion / déconnexion `V2xx LIVE · L5` propre depuis l’app bureau macOS (`OUT == 0x00`, `caffeinate` actif).
- [x] Jog incrémental (`0,1 / 1 / 10 / 50 mm`) et continu (souris + clavier) fluides sur X, Y et Z (`10–85 mm/s`).
- [x] Arrêt contrôlé immédiat (`0x78`) vérifié au relâchement, sur perte de focus (`window.blur`) et sur `Stop`.
- [x] `GoToCoordinates` synchronisé temps réel avec `SafeZ`, aperçu `ΔX/ΔY/ΔZ` et refus avant départ hors limites.
- [x] Pose manuelle séparée `X0`, `Y0`, `Z0` (`Dessus du brut` vs `Plateau / martyr`) sans altérer les autres axes ; chargement `.sbp` sans mouvement ni remise à zéro.
- [ ] Retour nominal sous Windows SB3 à confirmer par l’opérateur en fin de séance atelier.
