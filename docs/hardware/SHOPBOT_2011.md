# Fiche matérielle — ShopBot PRS (~2011)

> **Statut : gabarit pré-rempli (`M1` hors ligne, 2026-11-29).**
> Les valeurs non encore relevées devant la machine sont explicitement marquées `UNKNOWN` ou `HYPOTHESIS (déclaré par l’utilisateur)`. Cette fiche sera complétée avec les preuves issues de la collecte [collecte-m1/](collecte-m1/README.md).

## 1. Identification machine et armoire

| Champ | Valeur | Source / Confiance |
| --- | --- | --- |
| Modèle de machine | ShopBot PRS Gantry (~2011) | Déclaré utilisateur · `HYPOTHESIS` (à confirmer sur plaque signalétique) |
| Variante (PRS Standard vs Alpha) | `UNKNOWN` | À relever sur plaque / moteurs / configuration SB3 |
| Course utile XYZ (mm) | `UNKNOWN` | À relever dans les réglages SB3 et vérifier sur table |
| Modèle / révision carte contrôleur | V2xx (révision exacte `UNKNOWN`) | Déclaré utilisateur · `HYPOTHESIS` (photo PCB requise en `M1`) |
| Numéro de série / firmware visible sans requête | `UNKNOWN` | À relever sur étiquette / écran d’information SB3 (sans requête custom) |

## 2. Interface USB et postes hôtes

| Champ | Valeur | Source / Confiance |
| --- | --- | --- |
| Poste de référence actuel | PC Windows dédié sous SB3 (très peu utilisé, toujours supervisé) | Déclaré utilisateur · `CONFIRMED` |
| Version Windows / architecture | `UNKNOWN` | À collecter via `collecte-windows-sb3.ps1` |
| Version exacte de SB3 | `UNKNOWN` | À collecter via `collecte-windows-sb3.ps1` |
| Identifiants USB (`VID` / `PID`) | `VID_0403` probable (`PID` `UNKNOWN`) | `STRONGLY_INFERRED` (à confirmer via PnP + `.inf` Windows) |
| Mode pilote Windows (`FTD2XX` vs `VCP` / `COM#`) | `UNKNOWN` | À collecter via `collecte-windows-sb3.ps1` |
| Énumération USB passive sur macOS | `UNKNOWN` (création ou non de `/dev/cu.*`) | À collecter via `collecte-macos-usb.sh` |

## 3. Broche, capteurs et entrées/sorties

| Équipement | État déclaré / relevé | Câblage / Paramètres | Confiance |
| --- | --- | --- | --- |
| Broche | Électrobroche industrielle VFD | Modèle VFD, sortie marche/arrêt, commande vitesse : `UNKNOWN` | `HYPOTHESIS` (présence déclarée ; détails `UNKNOWN`) |
| Fins de course / proximité | Présents sur **X et Y uniquement** (aucun capteur haut sur Z) | Numéros d’entrées et polarité (NO/NC) : `UNKNOWN` | `HYPOTHESIS` (présence XY déclarée ; câblage `UNKNOWN`) |
| Platine de palpage Z (`Z-zero plate`) | Câblée sur une entrée du contrôleur | Numéro d’entrée : `UNKNOWN` ; épaisseur mesurée (mm) : `UNKNOWN` | `HYPOTHESIS` (présence déclarée ; mesure `UNKNOWN`) |
| Arrêt d’urgence (E-Stop) | Présent (emplacement et retour d’état logiciel à noter) | Numéro d’entrée / comportement coupure : `UNKNOWN` | `UNKNOWN` |
| Aspiration des copeaux | Asservissement prévu prochainement sur entrée/sortie du contrôleur | Numéro d’E/S et câblage : `UNKNOWN` (non encore raccordé) | `UNKNOWN` |

## 4. Configuration SB3 et macros locales de référence

- Emplacement `SbParts` / `Custom` : `UNKNOWN` (attendu `C:\SbParts\`).
- Fichiers `.sbc` / `.ini` / `my_variables.sbc` : en attente de collecte (`collecte-windows-sb3.ps1`).
- Macros locales (`C2`, `C3`, `C6`, `C7`…) : en attente de collecte.
- Corpus de fichiers `.sbp` réels de l’atelier : en attente de dépôt dans [tests/fixtures/sbp/](../../tests/fixtures/sbp/README.md).
