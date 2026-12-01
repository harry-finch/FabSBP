# Journal des captures atelier — `M2` (`R-003`)

Date de la séance : ____-__-__
Poste : Windows 7 Pro 64-bit / SB3 `3.8.42`
Outil de capture : `[ ] USBPcap 1.5.4.0 (USBPcapCMD)` / `[ ] Wireshark 3.6.24 + USBPcap`

## 1. Concentrateurs USB repérés (`USBPcapCMD`)

- Concentrateur de `ShopBot Controller (COM6)` : `\\.\USBPcap___`
- Concentrateur de `SpindleControl (COM7)` : `\\.\USBPcap___` (`[ ] Même concentrateur` / `[ ] Autre concentrateur`)

## 2. Journal horodaté des séquences

| Séquence | Fichier `.pcapng` | Heure début | Heure fin | Position XYZ départ / notes d’actions |
| --- | --- | --- | --- | --- |
| 01 — Ouverture SB3 & repos 20 s | `01-ouverture-repos.pcapng` | | | |
| 02 — Entrées à l’arrêt (`IN1` ×2, ±`IN5`) | `02-entrees-statut.pcapng` | | | Préciser quels boutons/capteurs touchés et dans quel ordre : |
| 03 — Jogs courts en l’air (`±X`, `±Y`, `±Z`) | `03-jogs-air.pcapng` | | | XYZ départ : `X=___ Y=___ Z=___` / XYZ fin : `X=___ Y=___ Z=___` |
| 04 — `test-air-m2.sbp` nominal en l’air | `04-sbp-air-nominal.pcapng` | | | Zéro en l’air fait (`broche OFF`) : `[ ] Oui` |
| 05 — `test-air-m2.sbp` + Pause / Resume / Abandon | `05-pause-reprise-abandon.pcapng` | | | Position en pause 1 : `X=___ Y=___ Z=___` ; pause 2 + abandon : |
| 05b *(facultatif)* — Variation d’avance live SB3 | `05b-feed-override.pcapng` | | | `[ ] Testé` / `[ ] Non disponible dans SB3 3.8.42` |
| 06 *(optionnel, sans fraise)* — `SpindleControl` (`COM7`) | `06-spindle-com7.pcapng` | | | `10000 -> 12000 -> OFF` (`[ ] Fait` / `[ ] Reporté`) |

## 3. Contrôle de remise en état

- Capture arrêtée (`USBPcapCMD` fermé) : `[ ] Oui`
- `USBPcap` désinstallé *(recommandé après collecte)* : `[ ] Oui` / `[ ] Laissé pour passe complémentaire`
- SB3 relancé après coupure de la capture et contrôleur `COM6` (fw `222`) reconnu normalement : `[ ] Oui`
- Remarques / anomalies éventuelles :
