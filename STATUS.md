# État du projet

**Jalon : M1 — Recherche statique, matériel et corpus OpenSBP atelier ([R-002](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md)), en cours (volet hors ligne terminé, en attente des relevés atelier `A-005`, 29/11/2026).** `M0` (`R-001`) livré. Suite : voir [ROADMAP.md](ROADMAP.md).

| Élément | État |
| --- | --- |
| Sources | Licences `MIT OR Apache-2.0`, documentation socle, recherche publique V2xx ([docs/protocol/V2XX_RESEARCH.md](docs/protocol/V2XX_RESEARCH.md)), gabarit matériel ([docs/hardware/SHOPBOT_2011.md](docs/hardware/SHOPBOT_2011.md)) et kit de collecte atelier ([docs/hardware/collecte-m1/](docs/hardware/collecte-m1/README.md)) prêts ; aucun code applicatif, `Cargo.toml` ou `package.json`. |
| Feuille de route | 1 livré sur 26 (`R-001` / `M0`, 4 %). `R-002` (`M1`) est `en-cours` (en attente de `A-005`) ; 6 éléments de la Vague 1 sont `specifiee` (`R-003`, `R-022`, `R-023`, `R-006`, `R-009`, `R-027`), 18 en `idee`. |
| Architecture | Frontières conceptuelles documentées dans [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) ; essais initiaux prévus depuis macOS avec PC Windows SB3 dédié conservé intact. |
| Git | Dépôt public `https://github.com/harry-finch/FabSBP` (`origin`) ; branche active `research/v2xx-protocol` (modifications M1 hors ligne prêtes localement, en attente d’accord pour commit/push). |
| Version à essayer | Aucune application, compilation ou adresse locale disponible. |
| Identité FabBoard | Figure `gantry` validée (`A-001`), couleur `#38BDF8`, agent principal `agy`, double licence `MIT OR Apache-2.0`. |
| Tests | Contrôles documentaires et syntaxe script macOS (`fabboard roadmap lint`, `bash -n collecte-macos-usb.sh`) verts ; aucun test applicatif exécutable. |
| Vérifié | `M0` validé (`A-003`, `A-004`), recherche documentaire publique V2xx/OpenSBP/FabMo, kit de collecte lecture seule vérifié et conformité FabBoard le 29 novembre 2026. |
| Non vérifié | Relevés physiques ShopBot PRS (~2011), identifiants `VID`/`PID` exacts, pilote Windows réel, énumération USB passive macOS, corpus `.sbp` atelier, protocole filaire V2xx, mouvements, broche et reprise. Aucun essai machine réalisé. |
| Autorité matérielle | `LEVEL 0 — OFFLINE / PASSIVE ONLY` (voir [docs/SAFETY.md](docs/SAFETY.md)) : aucune commande envoyée au contrôleur. |

## Points ouverts

- Action [A-005](roadmap/actions/A-005-fournir-les-releves-atelier-m1-shopbot-windows.md) en attente : collecte passive atelier (photos, PC Windows SB3, énumération USB macOS, 3–5 fichiers `.sbp` réels).
- Les 3 chantiers hors ligne déjà `specifiee` (`R-022` socle Rust, `R-009` `MachineProfile`, `R-006` OpenSBP) peuvent avancer sur Mac en parallèle de l’attente atelier si souhaité.

## À suivre

- Élément en cours : [R-002 — M1](roadmap/items/R-002-m1-recherche-statique-et-identification-du.md). Action en attente : `A-005` dans [roadmap/actions/](roadmap/actions/).
