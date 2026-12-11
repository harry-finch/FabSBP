# Sécurité et autorité matérielle

> **Niveau d’autorité matérielle actif : `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`M4.1`, `M4.2` `ADR-0002` Issue A, `M10`, `M11`, `M12.1`, `M12.2` et `M13` tous validés sur matériel réel le `2026-12-03`)**
>
> Les déplacements manuels, référencements XY (`IN2`/`IN3`), double palpage Z (`IN1`), et l’exécution automatique de fichiers `.sbp` à vide (`test-air-m2.sbp`, `trophee.sbp`, chaînage continu + interpolation sous-pas `0x03`/`0x05`, `Feed override`, `Pause/Reprendre`, `Stop/Abandon`) sont qualifiés depuis l’application bureau macOS avec **`OUT == 0x00` strict** (aucune commande `0xF0` ni Modbus broche). Aucune activation broche/sortie (`LEVEL 7` / `M15`) ni coupe matière (`LEVEL 8` / `M16`) n’est autorisée sans validation de `M14` puis accord explicite.

## 1. Principes non négociables

FabSBP pilote une fraiseuse CNC réelle (ShopBot PRS ~2011 avec électrobroche VFD). Les règles suivantes priment sur toute commodité logicielle ou esthétique :

1. **Progression explicite des niveaux d’autorité** : aucun jalon n’élargit silencieusement ce que le logiciel a le droit d’envoyer au matériel. Chaque changement de niveau exige une spécification validée, les preuves du jalon précédent et l’accord explicite de l’utilisateur.
2. **Preuve logicielle ≠ preuve physique** : une compilation réussie, un test vert sur faux contrôleur, un transfert USB réussi ou un acquittement (`ACK`) ne prouvent jamais qu’un mouvement physique est sûr.
3. **Honnêteté sur les essais** : ne jamais revendiquer une validation matérielle qui n’a pas été réalisée et observée par un opérateur humain devant la machine.
4. **Séparation des confiances** : une position logique (`ProgramState`) ou une étape cochée en interface ne prouve jamais la confiance physique (`MachineState`).
5. **Arrêt prioritaire** : l’arrêt d’urgence matériel (E-Stop) reste toujours souverain et à portée de main lors de tout essai ; côté logiciel, `Pause` et `Stop / Abandon` ne doivent jamais être masqués ni retardés par une boîte de confirmation.

### Arbitrage entre le poste et le téléphone

Chaque nouveau jog ou palpage mobile doit correspondre à la dernière prise de commande observée. Le démon invalide les gestes antérieurs lors d’un Stop ou d’une reprise de main au poste. En mode réel, une lecture ST50 absente ou vieille de plus de 1,5 s bloque l’admission d’un mouvement et le renouvellement du maintien. Un échange HTTP réussi ne rajeunit pas cette lecture.

Le maintien expire après 450 ms sans renouvellement. Le démon rattache le palpage au numéro d’opération du pilote, y compris entre deux phases de déplacement. Fermer ou révoquer la session interrompt le mouvement dont le téléphone a la charge. Un programme lancé au poste continue lorsqu’un téléphone qui le consulte se déconnecte. La commande explicite Stop peut, elle, arrêter ce programme. Ces délais sont ceux du logiciel. Le temps et la distance d’arrêt physiques restent à mesurer en atelier.

## 2. Échelle graduée d’autorité matérielle

| Niveau | Désignation | Autorisé | Strictement interdit | Jalons concernés |
| --- | --- | --- | --- | --- |
| **Niveau 0** | `OFFLINE ONLY` | Documentation, recherche statique hors ligne, relevé visuel, lecture de fichiers de config Windows SB3, énumération USB passive sans ouverture de canal. | Toute ouverture active de port, toute trame envoyée, tout mouvement, toute sortie. | `M0`, `M1` |
| **Niveau 1** | `PASSIVE OBSERVATION` | Capture passive sur le PC Windows pendant que l’utilisateur commande exclusivement SB3 ; rejeu et faux contrôleur hors ligne. | Toute émission d’octet par FabSBP ou un outil tiers vers le contrôleur. | `M2`, `M3` |
| **Niveau 2** | `READ-ONLY LIVE` | Connexion directe depuis macOS uniquement pour des requêtes dont le caractère strictement lecture seule est prouvé. | Toute écriture d’état/sortie, tout mouvement, toute commande aux effets incertains. | `M4`, `M5`–`M9A` |
| **Niveau 3** | `CONTROLLED NON-MOTION WRITE` | Interactions sans mouvement individuellement prouvées et approuvées, exécutées via le harnais CLI supervisé depuis macOS. | Tout mouvement d’axe, tout démarrage de broche sans autorisation dédiée. | `M10` |
| **Niveau 4** | `CONSTRAINED MOTION` | Premier déplacement FabSBP minime et lent sur un seul axe via CLI supervisé, broche coupée, protocole humain approuvé. | Mouvement multi-axes, vitesse normale, broche, exécution de fichier. | `M11` |
| **Niveau 5** | `MANUAL MOTION` | Jogging manuel borné et pose manuelle des zéros XY/Z (`M12.1`) ; puis, après qualification dédiée des capteurs, référencement XY et palpage Z motorisé (`M12.2`). | Exécution autonome de programme OpenSBP, broche non qualifiée. | `M12` |
| **Niveau 6** | `AUTOMATED NON-CUTTING JOB` | Exécution à vide d’un petit plan validé sans broche ni matière (`M13`), puis validation de la reprise sans coupe (`M14`). | Usinage matière, sorties dangereuses non qualifiées, scripts OpenSBP bruts. | `M13`, `M14` |
| **Niveau 7** | `SPINDLE / OUTPUT CONTROL` | Qualification supervisée de l’électrobroche VFD et des sorties/asservissements (dont aspiration copeaux si câblée). | Coupe matière non autorisée, activation automatique sans validation individuelle. | `M15` |
| **Niveau 8** | `CONTROLLED CUTTING` | Premier usinage supervisé sur matériau sacrifiable (`M16`), puis campagne de validation atelier (`M17`). | Injection volontaire de panne dangereuse pendant la coupe. | `M16`, `M17` |

## 3. Coexistence atelier Windows SB3 / macOS

- **Oracle de référence intact** : le PC Windows dédié exécutant SB3 reste la référence opérationnelle de la ShopBot. Aucune étape de recherche (`M1`–`M2`) ne doit altérer durablement ses pilotes, ses macros ou sa configuration.
- **Essais FabSBP depuis macOS** : les premiers essais directs (`M4.1`, `M10`, `M11`…) se font depuis le Mac de test en débranchant simplement le câble USB du PC Windows puis en le rebranchant sur Windows en fin de séance, avec vérification que SB3 retrouve un état nominal.
- **Continuité d’alimentation hôte** : dès `M4.1`, toute session connectée au contrôleur devra empêcher la mise en veille du système et la suspension USB afin d’éviter une perte de liaison silencieuse.

## 4. Garde-fous spécifiques aux capteurs et aux mouvements vers contact

Les fins de course X/Y et la platine de palpage Z sur `IN1` sont distincts du fin de course mécanique Z installé sur `IN5`. Pour ce dernier, l’essai du 7 décembre 2026 confirme la lecture des appuis manuels sur machine immobile. Son emploi pour arrêter l’axe en mouvement ou établir une origine machine Z reste à qualifier. [Relevé atelier IN5](protocol/TEST_PROTOCOL_M4_1.md#6-relevé-atelier-du-7-décembre-2026--fin-de-course-mécanique-z-sur-in5)

- Le référencement machine ne concerne que les axes explicitement dotés de capteurs dans le `MachineProfile`.
- La pose **manuelle** d’une référence Z (cale/feuille, `M12.1`) et le **palpage Z motorisé** jusqu’au contact de la platine (`M12.2`) sont séparés : aucun mouvement motorisé vers contact n’est autorisé tant que la lecture, la polarité et la latence de l’entrée platine Z n’ont pas été qualifiées séparément.

## 5. Liste de contrôle avant tout essai matériel actif (à partir de `M4.1` / `M10`)

À vérifier explicitement avec l’opérateur avant chaque séance active :

- [ ] Le jalon courant autorise explicitement l’action et le niveau d’autorité requis.
- [ ] L’identité exacte de la carte contrôleur et du profil machine est confirmée.
- [ ] La zone de travail est dégagée et la broche VFD ne peut pas démarrer de façon inattendue (coupe-circuit / absence d’outil coupant pour les essais à vide).
- [ ] L’arrêt d’urgence matériel (E-Stop) est physiquement accessible à portée de main.
- [ ] L’axe, le sens, la distance maximale et la vitesse plafonnée attendus sont annoncés avant l’envoi.
- [ ] La journalisation et la capture de séance sont actives, et la procédure d’arrêt/abandon est vérifiée.
- [ ] En fin de séance, le câble USB est remis sur le PC Windows et le retour nominal de SB3 est vérifié.

## 6. Porte de repli protocole (`M4.2` / `R-023`)

Si les preuves de `M1`–`M4.1` montrent que le pilotage direct du V2xx ne peut pas garantir une sécurité ou une visibilité suffisante, le projet n’insiste pas à l’aveugle : `ADR-0002` tranche explicitement entre :

- **Issue A** : pilotage direct V2xx viable avec visibilité suffisante ;
- **Issue B** : pilotage direct retenu avec reprise automatique bornée et priorité assumée à la reprise guidée ;
- **Issue C** : abandon du protocole direct au profit d’un adaptateur pilotant SB3 ;
- **Issue D** : étude d’un rétrofit de carte contrôleur.
