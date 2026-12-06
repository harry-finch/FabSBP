# Protocole d’essai atelier — `M14` (`R-018`) : Validation de la reprise sans usinage (`LEVEL 6`)

> **Date** : 2026-12-06
> **Jalon** : `M14` / `R-018`
> **Autorité matérielle** : `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (**broche strictement OFF**, **clé broche sur OFF**, **aucune fraise montée**, **aucune activation de sortie `0xF0` non nulle** : `OUT == 0x00` vérifié en permanence ; en exécution nominale aucune trame `0xF0` n’est émise, et sur `Stop` / `Abandon` / `Défaut` / `Déconnexion` le pilote émet explicitement une trame défensive de coupure totale `0xF0 00 00` et relit `ST50[49] == 0x00`).
> **Prérequis** : `M13` validé (`OUT == 0x00`), binaire `fabsbp-daemon` recompilé et aucun ancien démon résiduel en arrière-plan (`pkill -f fabsbp-daemon` avant de lancer `cd ui && npm run tauri dev`).

---

## 0. Préconditions de sécurité obligatoires avant tout mouvement

- [ ] **Aucune fraise montée** (ou pince vide / dégagée à grande hauteur).
- [ ] **Clé de sécurité broche sur `OFF`** (alimentation / autorisation broche physiquement coupée).
- [ ] **Bouton d’arrêt d’urgence rouge (`IN4`)** à portée immédiate de la main.
- [ ] **SB3 et Spindle Control fermés** sur le PC Windows ; câble USB contrôleur V2xx branché sur le Mac.
- [ ] **Plateau dégagé** sur toute l’enveloppe du fichier témoin (ex. `tests/fixtures/sbp/synthetic/01-contour-metrique.sbp` ou un fichier atelier testé en `M13`), avec **`Z0` manuel posé haut en l’air** (`>= 40 mm` au-dessus du martyr).
- [ ] Vérifier dans la barre supérieure : **`V2xx LIVE · L6 · OUT = 0x00`** après déverrouillage explicite de `LEVEL 6`.

---

## 1. Les 5 scénarios d’interruption et de reprise à valider

### Scénario 1 — Crash / fermeture et redémarrage de l’interface UI seule

**Objectif** : prouver que le démon `fabsbp-daemon` continue l’exécution sans perte de pas et que l’UI se reconnecte proprement sur le job actif.

1. Charger un fichier `.sbp` (durée ≥ 30 s) et lancer l’essai à vide `LEVEL 6` (confirmation EPI + arrêt d’urgence + clé broche `OFF`).
2. En plein trajet (vers 25–40 %), **fermer brutalement la fenêtre Tauri** (`Cmd+Q` ou fermeture fenêtre) **sans toucher au démon**.
3. Observer que la ShopBot **continue son trajet de façon fluide** (aucun arrêt parasite ni saccade).
4. Relancer immédiatement `cd ui && npm run tauri dev` :
   - [ ] L’interface se reconnecte au même `daemon_pid`, retrouve la progression en direct (`ST50`) et laisse le job aller à `Completed` (`OUT == 0x00`).
   - [ ] Noter la position finale `ST50` : exacte par rapport au point final attendu.

---

### Scénario 2 — Pause volontaire sans jog puis reprise directe (`±0 pas`)

**Objectif** : prouver que `Reprendre` reste bloqué pendant `PauseRequested`, s’active uniquement sur `PauseConfirmed`, respecte `Feed override`, et termine à `±0 pas`.

1. Lancer le fichier `.sbp` en `LEVEL 6`.
2. Cliquer sur **Pause** (ou barre `Espace`) en cours de segment :
   - [ ] L’état affiche brièvement **Pause demandée** (`Reprendre` désactivé), la broche remonte à `SafeZ`, puis l’état passe à **Pause confirmée**.
3. Modifier le curseur **Avance (`Feed override`)** (ex. `100 % → 75 %`).
4. Cliquer sur **Reprendre** (sans modale supplémentaire) :
   - [ ] La tête redescend à la hauteur `Z` de pause et reprend exactement à l’endroit interrompu (`±0 pas`) avec la nouvelle avance.
   - [ ] Vérifier la fin propre du trajet et `OUT == 0x00`.

---

### Scénario 3 — Pause volontaire + jog manuel → verrouillage reprise directe → ré-entrée (`SafeZ → XY → Z`)

**Objectif** : prouver qu’un déplacement manuel pendant la pause **interdit toute reprise directe** et impose la séquence de ré-entrée vérifiée par `ST50`.

1. Lancer le fichier `.sbp` en `LEVEL 6` et mettre en **Pause confirmée**.
2. Vérifier dans le panneau **Jog** que le mode **Continu** est désactivé en pause `LEVEL 6` (seul le jog **pas-à-pas borné** est autorisé).
3. Effectuer **deux déplacements pas-à-pas** (ex. `+10 mm` en `X`, puis `+10 mm` en `Y` ou `+5 mm` en `Z`) :
   - [ ] Le bandeau **Outil déplacé pendant la pause** apparaît immédiatement.
   - [ ] Le bouton **Reprendre** est **verrouillé** (impossible de reprendre directement).
4. Cliquer sur **Préparer la ré-entrée (SafeZ → XY)** :
   - [ ] La machine remonte d’abord à `SafeZ` (si nécessaire), puis revient exactement au-dessus des coordonnées `XY` de pause (`ST50` vérifié).
   - [ ] L’état passe à `ResumePreparation` et le bouton **Reprendre** se déverrouille.
5. Cliquer sur **Reprendre** :
   - [ ] Descente `Z` contrôlée vers la position exacte de pause puis fin de parcours sans décalage (`±0 pas`).

---

### Scénario 4 — Débranchement USB volontaire en plein trajet → perte de confiance → reprise guidée

**Objectif** : prouver que la perte USB dégrade immédiatement toute confiance physique, journalise `ControllerLost`, interdit `FastResume` et impose une **reprise guidée** sans rejouer les hooks `C2`/`C3`/`C9`.

1. Lancer le fichier `.sbp` en `LEVEL 6` et laisser confirmer plusieurs segments (ex. 25–40 %).
2. **Débrancher volontairement le câble USB** du contrôleur V2xx côté Mac :
   - [ ] La machine s’arrête (fin de tampon), FabSBP détecte la perte de liaison, passe en défaut (`Faulted`) et **invalide toute confiance physique** (`XY non référencé`, `X0 ?`, `Y0 ?`, `Z0 invalidé`).
3. **Rebrancher le câble USB** puis cliquer sur **Connecter V2xx** :
   - [ ] Le bandeau **Tâche interrompue détectée (Reprise guidée)** apparaît avec le dernier événement confirmé (`E000…`) et la ligne source de reprise.
   - [ ] Dans l’écran de reprise, le bouton **Lancer la reprise guidée (à vide L6)** reste **verrouillé** tant que :
     - `LEVEL 6` n’est pas redéverrouillé,
     - `Home XY (IN2/IN3)`, `X0/Y0` et `Z0` (en l’air) ne sont pas refaits,
     - les 4 cases de vérification opérateur ne sont pas cochées.
4. Cliquer sur **Retour au poste (refaire XY / Z0)**, refaire **Référencer XY**, reposer **X0/Y0** et **Z0 manuel en l’air**, puis déverrouiller **LEVEL 6**.
5. Rouvrir **Ouvrir la reprise**, cocher les 4 cases, cliquer sur **Lancer la reprise guidée (à vide L6)** et valider la fenêtre de confirmation (`EPI` + `Arrêt d’urgence` + `Clé broche OFF`) :
   - [ ] Aucun hook `C2`/`C3`/`C9` n’est rejoué.
   - [ ] La machine exécute **SafeZ → XY d’entrée → descente Z contrôlée** puis termine exactement le reste du fichier (`OUT == 0x00`).

---

### Scénario 5 — Redémarrage complet du démon + fichier `.sbp` ou profil modifié → `Refused` explicite

**Objectif** : prouver qu’aucune reprise n’est autorisée si le fichier `.sbp`, le profil machine ou le mode de contour a changé d’un seul octet.

1. Provoquer une interruption en l’air (comme au scénario 4, ou arrêter `fabsbp-daemon` pendant une pause).
2. Modifier **un seul caractère** dans le fichier `.sbp` (ou changer le mode de contour dans l’aperçu : `legacy` → `exact_stop` ou `blended`).
3. Redémarrer `fabsbp-daemon` / l’application bureau et recharger ce fichier `.sbp` :
   - [ ] Le bandeau rouge **Reprise refusée** s’affiche immédiatement avec la **cause exacte** (`empreinte SHA-256 du fichier .sbp modifiée`, `empreinte SHA-256 du profil machine modifiée`, ou `mode ou tolérance de contour modifié`) et le nom du journal.
   - [ ] Le bouton de reprise reste **bloqué sans contournement**.
4. Cliquer sur **Ignorer ce journal et repartir à zéro** :
   - [ ] Le refus disparaît proprement et un nouveau départ normal est possible.

---

## 2. Mesures complémentaires atelier (`M14` / `STATUS.md`)

À relever en fin de séance (`LEVEL 5`, broche `OFF`, sans fraise) :

| Mesure | Procédure rapide | Valeur observée |
|---|---|---|
| **Délai d’arrêt jog continu sur expiration du bail** | Maintenir un jog continu `X` ou `Y` lent (`25 mm/s`) puis fermer la fenêtre ou perdre le focus (`window.blur`) | `… ms` / `… mm` |
| **Distance d’arrêt `Z` sur relâchement / `Stop`** | Jog continu `Z` (`20 mm/s`), relâcher ou cliquer `Stop`, noter `ΔZ` entre l’instant du clic et `ST50` final | `… mm` |
| **Écart de position finale après reprise (`Scénarios 2, 3, 4`)** | Comparer `ST50` final avec la coordonnée finale attendue du `.sbp` | `ΔX=… / ΔY=… / ΔZ=… pas` |
| **Retour nominal Windows SB3** | Rebrancher le câble USB sur le PC Windows 7, ouvrir SB3 et vérifier `fw=222` + sondage normal | `[ ] OK` |

---

## 3. Critère de validation du jalon `M14`

`M14` (`R-018`) ne peut passer au statut `livree` qu’après validation explicite par l’opérateur des **5 scénarios** sur la ShopBot PRS réelle (avec rapport daté dans `DEVLOG.md`), **avant** tout accord d’ouverture de `M15` (`LEVEL 7` broche & sorties).
