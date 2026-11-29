# ADR-0001 : Isolation processus démon ↔ interface et canal IPC local

Statut : Proposée
Date : 2026-11-29

## Contexte

FabSBP pilote une fraiseuse CNC ShopBot PRS (~2011) équipée d’un contrôleur V2xx et d’une électrobroche VFD. L’interface graphique candidate (`Tauri v2 + Svelte 5`) repose sur une WebView système, tandis que le pilotage matériel exige un suivi déterministe de l’état machine (`ProgramState`, `ControllerState`, `MachineState`, `JobSetupState`, `ExecutionState`), une journalisation durable et une continuité de contrôle.

Un plantage, un gel ou une fermeture involontaire de l’interface graphique ne doit **jamais** provoquer de perte silencieuse du contrôleur, de corruption du journal ou d’impossibilité de reprendre/arrêter proprement la machine. De plus, les jalons `M10` et `M11` exécutent les premiers essais réels via un harnais CLI avant la construction de l’application bureau `M9`.

## Décision

1. **Séparation stricte en deux processus distincts** :
   - **`fabsbp-daemon`** : processus Rust autonome propriétaire exclusif du pilote matériel (`fabsbp-protocol`), des 5 domaines d’état (`fabsbp-core`), du moteur d’exécution, du prévol et du journal durable (`fabsbp-journal`). Il n’a **aucune** dépendance graphique.
   - **Clients légers (`fabsbp-cli` et future interface `Tauri v2 + Svelte 5`)** : clients sans autorité directe sur le port USB/série. L’interface n’est jamais la source de vérité ; elle affiche les instantanés (`DaemonSnapshot`) émis par le démon et lui soumet des requêtes typées (`DaemonRequest`).
2. **Transport IPC local orienté flux typé** :
   - Messages JSON délimités par fin de ligne (`NDJSON`) versionnés (`protocol_version`) circulant sur **Unix Domain Socket** sous macOS/Linux (permissions utilisateur `0600` dans le répertoire d’exécution local) et **Named Pipe** sous Windows.
   - Aucun port TCP ouvert sur le réseau par défaut.
3. **Comportement garanti en cas de perte ou de crash de l’interface** :
   - **Pendant un jogging manuel maintenu (`hold-to-jog`)** : le client émet un battement de cœur court ; la coupure du canal IPC, un `window.blur` ou l’expiration du délai commande immédiatement au démon un arrêt contrôlé des axes.
   - **Pendant une tâche automatique en cours** : le démon ne s’effondre pas avec l’interface ; il poursuit le suivi du contrôleur et du journal selon la politique de sécurité active (poursuite supervisée avec reconnexion de l’UI ou mise en pause contrôlée configurable), et l’UI qui se reconnecte recharge l’état réel directement depuis le démon.
   - **Réutilisation commune CLI / UI** : le harnais CLI de `M8`/`M10`/`M11` et la future application Tauri v2 (`M9.1`) parlent le même contrat de requêtes/réponses défini dans `fabsbp-daemon`.

## Alternatives envisagées

- **Moteur embarqué dans le processus Tauri principal** : rejeté. Un plantage du processus hôte ou un redémarrage UI interrompt immédiatement le pilote matériel, rend le dé-risquage CLI (`M10`–`M11`) moins fidèle au runtime final et mélange responsabilités d’affichage et de contrôle critique.
- **Serveur HTTP / WebSocket local sur `127.0.0.1`** : rejeté comme canal par défaut. Expose un port TCP à tous les processus/onglets locaux (nécessitant gestion de ports, CORS et jetons CSRF), alors que les sockets Unix / Named Pipes héritent directement de l’isolation utilisateur du système d’exploitation.

## Conséquences

- **Positif** : frontières compilées vérifiables par `cargo tree` (zéro crate graphique dans le cœur/démon), survie du démon à un redémarrage UI, identité d’architecture entre CLI et interface bureau, tests d’injection de panne UI simples en `M8` et `M14`.
- **Coût** : nécessité de versionner explicitement le protocole IPC (`DaemonRequest` / `DaemonResponse` / `DaemonSnapshot`) et de gérer le cycle de démarrage/rattachement du démon côté Tauri v2 (`M9.1`).
- **Compatibilité** : entièrement compatible macOS, Windows et Linux ; aucune dépendance réseau ni privilège administrateur requis.

## Validation

- Vérifiée en `M3.1` (`R-022`) par le découpage effectif du workspace Cargo (`cargo tree` sans dépendance UI dans le cœur/démon) et les tests de sérialisation déterministe des messages IPC dans `fabsbp-daemon`.
- Éprouvée dynamiquement en `M8` (`R-010`, injection de coupure client/démon sur faux contrôleur), en `M9.1` (`R-011`, attachement Tauri v2) et en `M14` (`R-018`, redémarrage UI sans usinage).
- Remise en cause uniquement si des mesures réelles de latence IPC dépassaient les contraintes de réactivité d’arrêt en jogging ou si une plateforme cible empêchait la gestion propre des Named Pipes / sockets locaux.
