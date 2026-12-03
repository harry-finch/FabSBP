# ADR-0002 — Stratégie contrôleur V2xx (Issue A : pilotage direct natif macOS/Windows)

- **Statut** : Accepté par l’utilisateur le 3 décembre 2026 (`M4.2` / `R-023` livré)
- **Date** : 3 décembre 2026
- **Décideur** : Utilisateur (opérateur atelier ShopBot PRS)
- **Références** : [V2XX_VIABILITY_ASSESSMENT.md](../protocol/V2XX_VIABILITY_ASSESSMENT.md), [V2XX_WIRE_FORMAT.md](../protocol/V2XX_WIRE_FORMAT.md), [TEST_PROTOCOL_M4_1.md](../protocol/TEST_PROTOCOL_M4_1.md), [SAFETY.md](../SAFETY.md)

---

## Contexte

Avant d’autoriser la moindre commande d’écriture (`M10` — `LEVEL 3`) ou de mouvement (`M11` — `LEVEL 4`) sur la ShopBot PRS (`PRSS052016I2SCB04414`, contrôleur V2xx `P/N 00249` fw `222`, broche HSD `COM7`), la feuille de route impose une porte d’arbitrage formelle (`M4.2`) entre quatre issues :

- **Issue A** : pilotage direct V2xx validé avec visibilité suffisante pour la suite nominale ;
- **Issue B** : pilotage direct avec visibilité partielle (reprise automatique fortement restreinte) ;
- **Issue C** : abandon du pilotage direct au profit d’un pilote pilotant SB3 sous Windows ;
- **Issue D** : étude de remplacement de la carte contrôleur.

## Preuves établies (`M1`–`M4.1`)

1. **Transport USB natif macOS sans pilote noyau (`CONFIRMED`, `M4.1` le `2026-12-03`)** : `fabsbp-protocol` (`nusb` / IOKit) ouvre et pilote directement les deux interfaces CP210x `0x10C4:0x83C4` (`ShopBotController…` à `921 600 8N1` et `SpindleControl…` à `9 600 8N1`), avec `103/103` sondages `PollStatus` sans erreur, lecture `ReadIdentity64` exacte (`PRSS052016I2S…`, `fw=222`), lecture Modbus RTU `12 007 tr/min` sur la broche, anti-veille `caffeinate`, fermeture propre `IFC_ENABLE = 0` et retour nominal immédiat sous Windows SB3 vérifié par l’opérateur.
2. **Séparation acquittement vs exécution (`CONFIRMED`, `M2`)** : le contrôleur distingue explicitement l’acceptation tampon (`ACK6`, 8 emplacements) de l’avancement physique des pas (`ST50`, `axis_steps[0..3]` et `total_steps_mod65536`).
3. **Entrées de sécurité en temps réel (`CONFIRMED`, `M2` + `M4.1`)** : la platine Z (`IN1`, `0x10`) et le bouton rouge Stop (`IN4`, `0x80`) ont basculé en direct devant la machine depuis macOS (`0x1F ↔ 0x0F` et `0x1F ↔ 0x9F`) avec `OUT=0x00` et `XYZ=(0, 0, 0)` strictement immobiles.

## Décision

**Retenir l’Issue A : pilotage direct du contrôleur ShopBot V2xx (`COM6`) et du variateur broche `SpindleControl` (`COM7`) depuis le démon Rust `fabsbp-daemon` via le transport CP210x natif espace utilisateur (`nusb`).**

### Garanties exactes autorisées pour `RecoveryPlan` (`M6`) et l’interface (`M9`)

1. **Position rapportée (`ControllerState`)** : l’interface est autorisée à afficher la position **mesurée par le contrôleur (`ST50`)** lorsqu’elle provient d’un sondage `0xE0` valide en direct (tout en continuant à distinguer visuellement toute valeur interpolée hors ligne).
2. **Avancement (`ExecutionState`)** : FabSBP distingue strictement :
   - *envoyé* (trame écrite sur USB),
   - *acquitté tampon* (`ACK6` reçu, bloc en file `0..8`),
   - *confirmé exécuté* (compteurs `ST50` atteignant les pas du bloc).
3. **Reprise (`RecoveryPlan`)** :
   - La *reprise rapide* (`FastResume`) n’est autorisée **que** si la confiance physique (`MachineState`) est demeurée intacte (ex. plantage de l’interface graphique seule pendant que le démon et le contrôleur restent synchrones).
   - Toute perte USB, arrêt d’urgence `IN4`, coupure d’alimentation ou intervention non maîtrisée impose la **reprise guidée** (`GuidedRecovery` : re-référencement XY + contrôle Z0 + ré-entrée `SafeZ → XY → Z`), la motorisation pas-à-pas étant en boucle ouverte.

## Conséquences

- **Aucun remodelage destructif** de la feuille de route `M10`–`M17` : le moteur `M8`, le journal `M6`, l’estimateur `M7` et l’application bureau `M9`–`M9A` déjà construits s’alignent directement sur ce contrat.
- **Montée en autorité strictement graduée** : cet ADR laisse l’autorité matérielle au niveau **`LEVEL 2`** ; le passage à **`LEVEL 3`** (`M10`), puis **`LEVEL 4`** (`M11`) et suivants exige chacun l’accord explicite de l’utilisateur et le respect de son protocole d’essai dédié.
- **Coexistence préservée** : le PC Windows SB3 demeure l’oracle de secours intact jusqu’à validation complète en atelier (`M17`).
