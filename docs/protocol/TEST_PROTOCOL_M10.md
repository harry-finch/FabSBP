# Protocole d’essai atelier — `M10` (`R-014` : Premiers essais réels sans mouvement `LEVEL 3`)

> **Autorité matérielle maximale : `LEVEL 3 — CONTROLLED NON-MOTION WRITE`**
> **Objectif** : valider depuis macOS que le pilote CP210x natif Rust (`nusb`) réalise proprement des écritures contrôlées **sans aucun mouvement ni commande de sortie `0xF0`** (`0xF9` taille de bloc, `0x81` écriture + relecture + restauration exacte des compteurs, tenue de liaison `0xE0` et optionnellement cycle RPM Modbus `COM7` **broche coupée**).

## 1. Prérequis sécurité obligatoires

- [ ] `M4.1` (`R-005`) et `M4.2` (`R-023` / `ADR-0002` Issue A) validés.
- [ ] **Clé / interrupteur broche sur `OFF`**, aucune fraise montée, zone dégagée.
- [ ] **Arrêt d’urgence (E-stop)** à portée de main.
- [ ] **SB3 et Spindle Control fermés** sur le PC Windows ; câbles USB branchés sur le Mac.

## 2. Garanties par construction (`live_non_motion.rs`)

- Sans `--live-non-motion`, la commande échoue fermé (`AuthorityDenied`) avant d’ouvrir USB.
- Le module `LEVEL 3` ne peut **ni émettre `0xF0`** (sorties/broche) **ni émettre aucun bloc de mouvement**.
- Restauration automatique systématique des compteurs matériels `XYZ` (`0x81`) et de la consigne RPM initiale (`COM7`).

## 3. Procédure

1. Vérifier la détection des 2 interfaces :
   ```sh
   cargo run -p fabsbp-cli -- probe list
   ```
2. Lancer l’essai `M10` complet (`0xF9`, `0x81` + restauration, tenue 40× `0xE0` = 10 s, + `COM7` RPM broche `OFF` + restauration) :
   ```sh
   cargo run -p fabsbp-cli -- probe non-motion --live-non-motion --soak-polls 40 --interval-ms 250 --include-spindle --test-rpm 10000
   ```
3. Vérifier le bilan (`Verdict M10 : PASS`, `exact=true`, `Sorties == 0x00 : true`, `stable=true`, zéro mouvement, zéro clic relais).
4. **Retour nominal Windows SB3** (en fin de séance ou avant/après `M11`) : rebrancher sur Windows et confirmer connexion SB3 nominale.
