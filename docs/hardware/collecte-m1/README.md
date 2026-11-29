# Kit de collecte atelier — Jalon `M1` (`R-002`)

> **Durée estimée sur place : ~15 minutes · Niveau d’autorité : `LEVEL 0 — OFFLINE / PASSIVE ONLY`.**
> Aucune commande n’est envoyée à la machine, aucun mouvement n’est déclenché, rien n’est installé ni modifié sur le PC Windows SB3.

---

## Avant de te rendre à l’atelier

- Copier tout ce dossier `docs/hardware/collecte-m1/` sur une **clé USB** (pour le PC Windows).
- Prendre ton **Mac**, un **smartphone** (photos) et un **pied à coulisse** (ou réglet précis pour la platine Z).
- **Sécurité avant tout** : broche VFD coupée (interrupteur / clé de verrouillage sur arrêt), zone dégagée, aucun outil en rotation.

---

## Étape 1 — Relevé visuel armoire & machine (~5 min)

Prendre **5 photos nettes** (si l’armoire est accessible en toute sécurité hors tension) :

1. **Plaque signalétique de la ShopBot PRS** (modèle exact : PRS Standard vs Alpha, numéro de série si utile).
2. **Carte contrôleur V2xx** : vue d’ensemble + gros plan sur la **sérigraphie de révision** (ex. `V203`, `V205`, `V210`…), l’étiquette firmware éventuelle et la puce USB (FTDI).
3. **Bornier entrées / sorties** : repérage des fils branchés (fins de course X et Y, platine Z, E-Stop, sortie broche VFD, bornes libres pour la future aspiration).
4. **Variateur VFD de la broche** : façade + plaque signalétique (marque, modèle, bornier de commande marche/arrêt et vitesse).
5. **Platine de palpage Z** (`Z-zero plate`) et pince crocodile / câble.

Noter dans [FICHE_RELEVE_ATELIER.md](FICHE_RELEVE_ATELIER.md) :
- l’**épaisseur mesurée de la platine Z** (en mm, au pied à coulisse) ;
- les **dimensions utiles approximatives de la table** (X × Y × Z) ;
- si l’E-Stop coupe physiquement les moteurs/broche et remonte un état dans SB3.

---

## Étape 2 — Collecte statique sur le PC Windows SB3 (~5 min, 100 % lecture seule)

> Le PC Windows est allumé et la carte contrôleur est branchée en USB (comme d’habitude, SB3 fermé ou au repos, **sans lancer aucun mouvement**).

### Option A — Automatique avec le script fourni (recommandée)

1. Brancher la clé USB sur le PC Windows et ouvrir le dossier `collecte-m1`.
2. Ouvrir une fenêtre **PowerShell** dans ce dossier (Maj + clic droit dans le dossier → *Ouvrir une fenêtre PowerShell ici* ou *Ouvrir dans le Terminal*), puis lancer :

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\collecte-windows-sb3.ps1
   ```

3. Le script crée un sous-dossier **`resultat-windows-sb3/`** sur la clé USB. Il est **100 % lecture seule** :
   - il n’ouvre **jamais** de port COM ni de canal USB ;
   - il ne modifie **aucun** fichier ni pilote Windows ;
   - il ne copie **aucun** exécutable ou DLL propriétaire (`.exe`, `.dll`, `.sys`) : il relève uniquement leurs noms/versions dans un fichier texte, ainsi que les fichiers texte de configuration (`.inf`, `.sbc`, `.ini`, macros `C2`/`C3`/`C6`/`C7`).

### Option B — Si PowerShell est bloqué sur le PC Windows (secours manuel)

1. Ouvrir le **Gestionnaire de périphériques** → rubriques *Ports (COM et LPT)* et *Contrôleurs de bus USB* → double-clic sur le périphérique ShopBot / FTDI → onglet **Détails** → noter *Numéros d’identification du matériel* (`VID_…&PID_…`) et l’onglet **Pilote** (fournisseur, version, nom du pilote).
2. Copier sur la clé USB uniquement les fichiers **texte** trouvés dans :
   - `C:\SbParts\` et `C:\SbParts\Custom\` (fichiers `.sbc`, `.ini`, `my_variables.sbc`, `C2.sbp`, `C3.sbp`, `C6.sbp`, `C7.sbp`) ;
   - les fichiers `.inf` (texte seul) dans `C:\Program Files (x86)\ShopBot\ShopBot3\Drivers\` (ou `C:\Program Files\ShopBot\…`).

### Collecte du corpus OpenSBP réel (indispensable pour `M5`)

- Copier **3 à 5 fichiers `.sbp` réels** que tu utilises habituellement sur cette machine (ex. découpe simple, poche, plusieurs outils ou pauses, fichier typique de ton post-processeur actuel) dans **`resultat-windows-sb3/05-corpus-sbp/`**.

---

## Étape 3 — Énumération USB passive sur ton Mac (~2 min)

> **Important :** broche VFD coupée. On ne lance aucun logiciel série et on n’envoie **aucun octet** à la carte.

1. Débrancher le câble USB de la ShopBot du PC Windows et le brancher sur ton **Mac** (armoire contrôleur allumée, broche coupée).
2. Sur ton Mac, ouvrir un terminal dans le dossier du projet et lancer :

   ```sh
   ./docs/hardware/collecte-m1/collecte-macos-usb.sh
   ```

   Ce script exécute uniquement des commandes macOS en lecture seule (`system_profiler SPUSBDataType`, `ioreg -p IOUSB -l`, `ls -la /dev/cu.* /dev/tty.*`) et écrit **`docs/hardware/collecte-m1/resultat-macos-usb.txt`**.
3. **Débrancher immédiatement** le câble USB du Mac et le **rebrancher sur le PC Windows**.

---

## Étape 4 — Contrôle de retour nominal sur Windows SB3 (~1 min)

1. Lancer **SB3** sur le PC Windows (sans bouger les axes ni démarrer la broche).
2. Vérifier que SB3 reconnaît normalement le contrôleur (aucune erreur de connexion ni perte de port COM).
3. Relever dans la fenêtre SB3 (sans rien modifier) :
   - la **version exacte de SB3** affichée ;
   - la **version du firmware** si SB3 l’affiche à l’ouverture ou dans *Aide / À propos* ;
   - le **numéro de port COM** ou mode de liaison indiqué.
4. Quitter SB3 et cocher la confirmation de retour nominal dans [FICHE_RELEVE_ATELIER.md](FICHE_RELEVE_ATELIER.md).

---

## Étape 5 — Me transmettre les résultats

De retour sur ton Mac :
- copier `resultat-windows-sb3/` (depuis la clé USB) et les photos dans `docs/hardware/collecte-m1/` (ces dossiers `resultat-*` et `photos/` sont dans `.gitignore` pour ne rien publier de brut ou de personnel sur GitHub) ;
- remplir [FICHE_RELEVE_ATELIER.md](FICHE_RELEVE_ATELIER.md) ;
- répondre sur l’action **`A-005`** dans FabBoard (ou directement dans notre conversation) : je trierai, anonymiserai si besoin, mettrai à jour `SHOPBOT_2011.md`, `V2XX_RESEARCH.md` et `tests/fixtures/sbp/`, puis on clôturera `M1`.
