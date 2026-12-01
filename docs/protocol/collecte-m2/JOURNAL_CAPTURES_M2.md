# Journal des captures atelier — `M2` (`R-003`)

Date de la séance : 2026-12-01
Poste : Windows 7 Pro 64-bit / SB3 `3.8.42`
Outil de capture : `[X] USBPcap 1.5.4.0 (USBPcapCMD)` / `[ ] Wireshark 3.6.24 + USBPcap`

## 1. Concentrateurs USB repérés (`USBPcapCMD`)

- Concentrateur de `ShopBot Controller (COM6)` : `\\.\USBPcap2` (`bus=2, dev=2`)
- Concentrateur de `SpindleControl (COM7)` : `\\.\USBPcap2` (`bus=2, dev=3`) (`[X] Même concentrateur` / `[ ] Autre concentrateur`)

## 2. Journal horodaté des séquences

| Séquence | Fichier `.pcapng` (hors Git, `captures/`) | Durée / paquets | Constats & notes d’actions |
| --- | --- | --- | --- |
| 01 — Ouverture SB3 & repos 20 s | `01-ouverture-repos.pcapng` | `44,0 s` · `2 929 pkts` | Init CP210x `921 600 bps 8N1`, lecture identité `0x80 40`, polling `0xE0` → `ST50` (`0xDE` = fw `222`). |
| 02 — Entrées / palpage Z (`IN1`) | `02-entrees-statut-16h40.pcapng` | `109,2 s` · `8 736 pkts` | Palpage Z complet (`C2`) avec platine `3,2 mm` : descente `128 B`, contact `IN1` (`0x1F → 0x0F`, arrêt matériel exact à `Z=-9200`), écriture `0x81` `Z=289` (`3,20 mm`), 2e passe + remontée `25,40 mm`. |
| 03 — Jogs courts en l’air (`±X`, `±Y`, `±Z`) | `03-jogs-air.pcapng` | `74,6 s` · `~5 000 pkts` | 6 jogs `1024 B` (`±30 mm` X, `±30 mm` Y, `+14,6 / -15 mm` Z) décodés à **`±0 pas`** face aux compteurs `ST50`. |
| 04 — `test-air-m2.sbp` nominal en l’air | `04-sbp-air-nominal.pcapng` | `61,2 s` · `~2 000 pkts` | Zéro en l’air (`0x81` → `0,0,0`), carré `40×40 mm` + arc `CG` (`106 × 192 B`, `16 534 pas` décodés à `±0 pas`), `PAUSE 2`, retour `0,0,20`. |
| 05 — `test-air-m2.sbp` + Pause / Resume / Abandon | `05-pause-reprise-abandon.pcapng` | `94,7 s` · `~2 500 pkts` | Pause 1 à `(40,00, 30,15, 10,00)` + relevage Z `25,40` + reprise + Pause 2 à `(0,00, 6,84, 10,00)` + relevage + abandon propre (`c0`, `fb`, `f0 00`). |
| 06 — Broche (`TR 10000 / C6 / TR 12000 / C7`) | `06-spindle-com7.pcapng` | `25,6 s` · `1 836 pkts` | `OUT4` (`0x08`) + `OUT1` (`0x09`) activés sur `COM6` pendant ~10 s ; **zéro octet envoyé sur `COM7` (`SpindleControl`)** ; l’opérateur confirme que la vitesse broche ne variait pas. |
| 07 — Ouverture SB3, `C3` (X/Y0) & fermeture propre | `07-xy0.pcapng` | `46,1 s` · `1 175 bulk` | **Cartographie exacte `IN2` (`0x20`, X prox) et `IN3` (`0x40`, Y prox)**, arrêt matériel `0x40` (`exp`/`mask`), décalages capteur (`X=-94 pas / -1,30 mm`, `Y=-72 pas / -1,00 mm`, répétabilité `0,04 mm`), `130/130` checksums exacts, fermeture propre SB3 (`c0`, `fb`, `f0 00`, `IFC_ENABLE=0`). |
| 08 — `Spindle Control.exe` (`COM7` actif) | `08-spindle.pcapng` | `29,5 s` · `98 bulk dev=3` | **Protocole `COM7` décodé à 100 % : Modbus RTU (`9 600 bps 8N1`, esclave `0x01`, CRC-16 vérifié 5/5)** — lecture RPM registre `0x0023` (FC `0x03`), écriture RPM registre `0x0280` (FC `0x10`, `10 000` et `12 000 tr/min` confirmés en direct sur la broche !). |

## 3. Contrôle de remise en état

- Capture arrêtée (`USBPcapCMD` fermé) : `[X] Oui`
- SB3 relancé après coupure de la capture et contrôleur `COM6` (fw `222`) reconnu normalement : `[X] Oui` (confirmé par l’utilisateur : « oui tout fonctionne bien »).
