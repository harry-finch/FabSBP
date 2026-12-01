---
id: A-013
type: valider
titre: "Valider la spécification filaire V2XX_WIRE_FORMAT.md (M2) avant M3.2 / M4"
element: R-003
statut: fait
cree: 2026-12-01
par: agent
fait: 2026-12-01
---

Où : docs/protocol/V2XX_WIRE_FORMAT.md, docs/protocol/samples/m2-annotated-samples.json et docs/protocol/collecte-m2/JOURNAL_CAPTURES_M2.md. Quoi faire : relire le décodage complet du protocole ShopBot V2xx fw 222 (CP210x 921600 8N1, ST50 avec compteurs matériels XYZ exacts, ACK6 tampon 8 emplacements, bytecode de pas 377/377 checksums exacts à ±0 pas, pause propre en <1 s, palpage Z sur IN1, silence COM7) et autoriser explicitement le passage à M3.2 (R-004 : décodeur Rust & faux contrôleur hors ligne). Quoi répondre : « M2 validé, feu vert pour M3.2 » (ou ajustements).

## Réponse

Spécification filaire V2xx (COM6 + COM7 Modbus RTU) validée par l'utilisateur, feu vert pour pousser et enchaîner sur M3.2 (R-004).
