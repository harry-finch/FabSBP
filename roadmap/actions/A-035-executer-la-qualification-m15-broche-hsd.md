---
id: A-035
type: tester
titre: "Exécuter la qualification M15 broche HSD & sorties (LEVEL 7, après validation M14)"
element: R-019
statut: a-faire
cree: 2026-12-06
par: agent
fait:
---

**Précondition impérative** : valider d’abord `M14` ([A-033](A-033-executer-la-campagne-m14-de-reprise-en-air.md)).

Suivre [docs/protocol/TEST_PROTOCOL_M15.md](../../docs/protocol/TEST_PROTOCOL_M15.md) (**sans fraise**, zone dégagée, lunettes + casque + Stop rouge à portée) :
1. **Phase 0 (`LEVEL 2` lecture seule, clé broche `OFF`)** : lancer `cargo run -p fabsbp-cli -- probe spindle-scan --live-read-only` pour relever les registres Modbus du variateur (`RUN`, fréquence réelle, **courant / charge moteur**, défauts).
2. **Phases 1–3 (`LEVEL 7` déverrouillé dans le menu V2xx)** : tester le bouton manuel **Broche** (`10 000` puis `12 000 tr/min` vérifiés sur `COM7`, sur l’afficheur VFD et à l’oreille), la coupure immédiate sans modale, la coupure sur `Pause`/`Stop`/`IN4`, et relever la ligne de base courant/charge à vide.
3. **Phase 4** : vérifier l’aspiration si câblée, puis confirmer le retour nominal sous Windows SB3.
