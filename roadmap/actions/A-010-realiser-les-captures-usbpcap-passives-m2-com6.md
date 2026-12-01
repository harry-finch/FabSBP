---
id: A-010
type: fournir
titre: "Réaliser les captures USBPcap passives M2 (COM6/COM7) sous SB3 et remplir le journal"
element: R-003
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-01
---

Où : kit prêt dans docs/protocol/collecte-m2/ (protocole complet dans docs/protocol/CAPTURE_PROTOCOL.md, journal JOURNAL_CAPTURES_M2.md, fichier témoin en l'air sans broche test-air-m2.sbp). Quoi faire : installer USBPcap 1.5.4.0 sur le PC Windows 7 SB3, enregistrer les 5 (+1 optionnelle) captures .pcapng via USBPcapCMD.exe pendant les gestes sous SB3 en l'air (broche OFF), vérifier le retour nominal SB3 puis déposer les .pcapng dans docs/protocol/collecte-m2/captures/ (ignoré par Git) avec le journal rempli. Quoi répondre : « captures M2 prêtes dans collecte-m2/captures ».

## Réponse

6 captures passives USBPcap (01 à 06) déposées dans docs/protocol/collecte-m2/captures/, retour nominal SB3 confirmé par l'utilisateur.
