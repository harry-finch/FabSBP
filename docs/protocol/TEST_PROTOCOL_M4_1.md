# Protocole d’essai atelier — `M4.1` (`R-005` : Connexion réelle macOS en lecture seule)

> **Autorité matérielle maximale : `LEVEL 2 — READ-ONLY LIVE`**
> **Objectif** : établir la toute première connexion USB directe depuis le Mac vers la ShopBot PRS (`V2xx`, fw `222`) — et optionnellement vers `SpindleControl` — en **lecture seule stricte**, vérifier les entrées en direct sans aucun mouvement, puis confirmer le retour nominal immédiat sur le PC Windows SB3.
> **Durée estimée à l’atelier** : ~5 minutes.

---

## 1. Ce que FabSBP est autorisé à envoyer (et ce qui est impossible)

Le module [crates/fabsbp-protocol/src/live_readonly.rs](../../crates/fabsbp-protocol/src/live_readonly.rs) ne contient **par construction** que trois requêtes prouvées sans effet de bord en `M2` ([V2XX_WIRE_FORMAT.md](V2XX_WIRE_FORMAT.md)) :

| Interface USB (`0x10C4:0x83C4`) | Requête envoyée | Réponse attendue | Effet machine |
| --- | --- | --- | --- |
| `SHOPBOTCONTROLLER…` (`921 600 8N1`) | `80 40 ff ff ff ff` (`ReadIdentity64`) | `64 B` ASCII (`PRSS052016I2S…`) | **Aucun** (lecture seule) |
| `SHOPBOTCONTROLLER…` (`921 600 8N1`) | `e0 ff ff ff ff ff` (`PollStatus`) | `50 B` (`ST50` : `fw`, `IN`, `XYZ`, `OUT`) | **Aucun** (lecture seule) |
| `SPINDLECONTROL…` (`9 600 8N1`, optionnel) | `01 03 00 23 00 01 75 c0` (`Modbus FC 0x03`) | `7 B` (`RPM` + CRC-16) | **Aucun** (lecture seule) |

- **Impossible à émettre** dans cette commande : aucun bloc de mouvement, aucun `0xF0` (sorties/broche), aucun `0x81` (écriture position), aucun `0xF9`, aucun `FC 0x10` (écriture vitesse broche).
- **Fermeture propre** : `IFC_ENABLE = 0` envoyé automatiquement en fin de commande, et anti-veille macOS (`caffeinate`) actif pendant toute la session.

---

## 2. Vérifications de sécurité préalables (OBLIGATOIRES avant branchement)

- [ ] **Broche à l’arrêt complet** (clé / interrupteur broche sur `OFF` ou variateur hors commande de marche).
- [ ] **Aucune fraise montée** (ou zone de broche totalement dégagée).
- [ ] **Arrêt d’urgence (E-stop) accessible** à portée de main.
- [ ] **SB3 et Spindle Control fermés proprement** sur le PC Windows avant de débrancher le(s) câble(s) USB.
- [ ] **Mac sur secteur** (ou batterie > 30 %), terminal ouvert dans `/Users/mugen/Documents/01_Projets/FabSBP`.

---

## 3. Procédure pas-à-pas

### Étape 1 — Détection USB passive (`LEVEL 0`, sans ouvrir le port)

1. Brancher le câble USB du **contrôleur ShopBot V2xx** sur le Mac (et optionnellement celui de `SpindleControl` si souhaité pour l’étape 3).
2. Exécuter :

```sh
cargo run -p fabsbp-cli -- probe list
```

**Résultat attendu** :
- Le contrôleur apparaît avec `V2xxController | serial=SHOPBOTCONTROLLER…` (et `SpindleControl | serial=SPINDLECONTROL…` si le 2e câble est branché).
- Aucun mouvement, aucun clic de relais, aucun bruit anormal.

---

### Étape 2 — Sonde V2xx lecture seule + test des entrées (`LEVEL 2`)

Exécuter une fenêtre de **10 secondes** (`40` sondages toutes les `250 ms`) :

```sh
cargo run -p fabsbp-cli -- probe read-only --live-read-only --polls 40 --interval-ms 250
```

**Pendant que les lignes `#01` à `#40` défilent (10 s), sans rien déplacer** :
1. **Observer les 3 premières lignes au repos** : vérifier `fw=222`, `OUT=0x00`, `XYZ` strictement immobiles.
2. **Toucher brièvement la platine Z (`IN1`) contre la pince/corps de broche** pendant ~1 seconde : vérifier l’apparition de `<<< BASCULEMENT ENTRÉE` (`IN1` passe de `1` à `0`, `IN_lo` passe de `0x1F` à `0x0F` ou inversement).
3. **Bonus utile (sans risque)** : si le bouton rouge/arrêt ou l’entrée `IN5` est accessible, l’actionner brièvement pendant le défilement pour **relever quel bit change dans `IN_lo` ou `IN_hi`** (permet de confirmer le câblage exact de `IN5` qui était `UNKNOWN` en `M2` !).
4. En fin de boucle, vérifier le bilan affiché :
   - `Anti-veille macOS : actif (caffeinate)`
   - `Identité 64 B     : PRSS052016I2S…`
   - `Firmware == 222   : true`
   - `Sorties == 0x00   : true`
   - `Positions stables : true`

---

### Étape 3 (optionnelle) — Lecture RPM `SpindleControl` (`COM7`, Modbus `FC 0x03`)

Si le câble USB de `SpindleControl` est également branché sur le Mac :

```sh
cargo run -p fabsbp-cli -- probe read-only --live-read-only --polls 3 --include-spindle
```

**Résultat attendu** :
- Ligne finale `SpindleControl : SPINDLECONTROL… | esclave 0x01 | RPM lu (reg 0x0023) = <vitesse> tr/min` (ex. `12000 tr/min`), conforme à la consigne actuelle du variateur, sans aucune écriture.

---

### Étape 4 — Retour nominal sur le PC Windows SB3 (OBLIGATOIRE)

1. Débrancher le(s) câble(s) USB du Mac et les rebrancher sur le PC Windows.
2. Ouvrir **SB3** (et **Spindle Control** si testé à l’étape 3).
3. Vérifier que SB3 se connecte normalement, affiche les entrées/positions sans erreur et que rien n’a été perturbé.

---

## 4. Conditions d’arrêt immédiat

Interrompre immédiatement l’essai (`Ctrl+C`, débrancher l’USB du Mac, appuyer sur E-stop si nécessaire) si :
- un moteur émet un bruit inhabituel ou bouge même imperceptiblement ;
- un relais claque ou une sortie (`OUT`) s’active ;
- la commande retourne une erreur USB répétée.

---

## 5. Compte-rendu à transmettre après l’essai

Copier-coller simplement dans la discussion :
1. La sortie terminal de `probe list` et `probe read-only` (le bilan + les lignes où `<<< BASCULEMENT ENTRÉE` est apparu).
2. La confirmation : **« aucun mouvement / aucun clic relais / retour nominal SB3 OK »**.
3. Si `IN5` a été testé, la valeur hexadécimale observée sur `IN_lo` / `IN_hi` lors de l’appui.
