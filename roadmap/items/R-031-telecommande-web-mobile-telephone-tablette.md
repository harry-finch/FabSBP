---
id: R-031
titre: "Télécommande web mobile (téléphone / tablette) protégée par mot de passe de session"
resume: "Exposer sur demande une interface web locale (API + page mobile dans le démon) protégée par mot de passe temporaire de session pour déplacer la fraise, lancer un palpage Z et mettre en pause ou arrêter un usinage depuis un téléphone ou une tablette sur le Wi-Fi atelier."
statut: a-tester
jalon: M9
cree: 2026-12-03
maj: 2026-12-07
livree:
---

## But

Positionner la fraise et préparer le palpage Z en restant près du brut, avec la machine en vue et l’arrêt d’urgence matériel à portée. Pendant un programme, le téléphone ou la tablette donne accès à l’état, à Pause et à Stop. Le poste principal garde la maîtrise de la session.

## Inclus

- Depuis le poste, ouvrir à la demande une session sur le Wi-Fi de l’atelier. Afficher l’adresse locale et un mot de passe temporaire généré pour cette session. Utiliser une liaison chiffrée avec une identité du poste vérifiable par le navigateur. Afficher la durée de validité sur le poste. À l’échéance, à la fermeture de session ou au redémarrage du démon, fermer l’accès et invalider les identifiants. Le service est fermé par défaut.
- Autoriser un seul appareil mobile à commander à la fois. Indiquer au poste qui a la main et permettre la révocation immédiate. Sérialiser les mouvements du poste et du mobile. Les commandes locales Pause et Stop restent prioritaires pendant toute la session.
- Sur téléphone et tablette, afficher le mode simulation ou machine, la connexion, les coordonnées avec repère et unités, la confiance XY/Z et l’alarme active. Une télémétrie périmée est signalée et bloque tout nouveau mouvement. Les libellés de commande suivent la langue du poste.
- En préparation, proposer deux modes de jog distincts sur X, Y et Z. Un appui en mode Pas demande un seul incrément. En mode Continu, maintenir une direction déplace un seul axe et relâcher demande l’arrêt. Appliquer les limites de course et de vitesse du démon. Un nouveau geste est nécessaire pour changer d’axe ou repartir.
- Offrir le palpage Z avec la confirmation R-041 sur le mobile. Montrer la surface visée et celle attendue par le programme, demander la cale, la pince et la surface observée, puis appliquer les mêmes règles de refus que sur le poste. Une confirmation est liée à la position, au profil et au fichier en cours.
- Pendant un programme actif ou en pause, conserver la consultation, Pause et Stop selon l’état. Le repositionnement après pause et la reprise se font au poste. Afficher la demande d’arrêt puis l’état rapporté par le démon. Le bouton mobile commande l’arrêt logiciel de FabSBP.

## Hors périmètre

Accès Internet ou cloud, plusieurs mobiles commandant simultanément, démarrage ou reprise de programme, réglage des sorties ou de la broche, changement de niveau d’autorité, référencement XY, envoi d’un fichier ou d’une commande libre. L’arrêt d’urgence demeure le dispositif physique de la machine.

## Dépendances

- R-011 pour le démon et l’IPC privé, R-016 pour le jog, R-026 et R-041 pour le palpage, R-017 pour Pause et Stop. L’interface web expose uniquement la liste d’actions mobiles. L’IPC général du poste reste privé. [Décision d’isolation du démon](../../docs/adr/ADR-0001-isolation-demon-et-ipc.md)
- Réutiliser le bail de jog du pilote et ses limites. Sa durée actuelle de 450 ms borne la validité logicielle du maintien. Le délai et la distance d’arrêt physiques se mesurent en atelier. Les premiers essais portent sur le simulateur. Un essai réel du nouveau parcours nécessite l’accord opérateur au niveau applicable. [Pilote de jog](../../crates/fabsbp-protocol/src/live_manual.rs) · [Autorité matérielle](../../docs/SAFETY.md)

## Critères d'acceptation

- Avant activation, aucun port de télécommande n’écoute. Sans authentification, un client ne lit aucune donnée machine et ne déclenche aucune action. Tester le mot de passe erroné, les tentatives répétées, l’origine web non autorisée, un second appareil et la réutilisation d’une session expirée ou révoquée. Les secrets restent absents de l’URL, des journaux et des exports.
- Sur faux contrôleur, un appui en mode Pas produit un seul déplacement borné, y compris si la requête est retransmise. Pour un maintien, vérifier le relâchement, l’annulation du toucher, le verrouillage de l’écran, la perte Wi-Fi et la reprise de main locale. À défaut de relâchement reçu, le démon demande l’arrêt à l’expiration du bail. Un message retardé, un autre doigt ou la reconnexion ne relance pas le jog.
- Sur faux contrôleur, une cale ou une pince non confirmée, une discordance bloquante ou un changement de contexte interdit le palpage. Perdre la session mobile interrompt le palpage qu’elle a engagé. Le démon publie Z0 uniquement si le cycle a été confirmé. Un ordre rejoué ne lance pas un second cycle.
- Sur un programme simulé lancé au poste, Pause et Stop restent accessibles sans confirmation supplémentaire. Perdre le Wi-Fi de la télécommande pendant la simple consultation conserve la politique du démon pour le programme en cours. Au retour, le mobile relit son état. Une commande dont la réception est inconnue est signalée et ne repart pas automatiquement.

## Vérifications de l'utilisateur

- Sur le Wi-Fi de l’atelier avec le simulateur, essayer le jog par pas et par maintien, verrouiller l’écran pendant le maintien, puis reprendre la main au poste et vérifier les deux affichages.
- Depuis le mobile en simulation, tester le palpage sur brut et martyr, annuler un essai, puis demander Pause et Stop sur un programme démarré au poste. Avant un usage réel, vérifier le parcours et l’arrêt du jog avec l’opérateur selon le protocole d’atelier autorisé.
