# Kit de collecte atelier — `M2` (`R-003`, `LEVEL 1 — PASSIVE OBSERVATION`)

Ce dossier contient tout ce qu’il faut emporter sur une clé USB pour la séance de capture passive sur le PC Windows 7 SB3 :

1. [CAPTURE_PROTOCOL.md](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/CAPTURE_PROTOCOL.md) — procédure complète pas à pas (`USBPcap` v1.5.4.0 seul via `USBPcapCMD.exe`, compatible Windows 7 64-bit).
2. [JOURNAL_CAPTURES_M2.md](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/collecte-m2/JOURNAL_CAPTURES_M2.md) — fiche d’horodatage à remplir pendant les 5 (+1 optionnelle) séquences.
3. [test-air-m2.sbp](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/protocol/collecte-m2/test-air-m2.sbp) — mini fichier OpenSBP témoin **sans broche** (mouvements lents en l’air `40 × 40 mm` + arc `CG` + `PAUSE 2`) pour les séquences 04 et 05.

## À ajouter sur la clé USB (hors Git)

- `USBPcapSetup-1.5.4.0.exe` (téléchargé depuis `https://github.com/desowin/usbpcap/releases/tag/1.5.4.0`).

## Où déposer les captures au retour sur Mac

Copier les `.pcapng` enregistrés dans :

```text
docs/protocol/collecte-m2/captures/
```

Ce dossier et tous les `*.pcapng` / `*.pcap` sont **ignorés par `.gitignore`** et ne seront jamais publiés sur GitHub.
