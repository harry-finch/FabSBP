---
id: R-028
titre: "Palette de commandes clavier (⌘K) et outils de debug"
resume: "Ajouter une palette clavier (⌘K) pour la navigation rapide, le diagnostic temps réel (ST50, COM7, tampon, export) et l’accès sécurisé aux panneaux machine sans exécution physique aveugle."
statut: a-tester
jalon: M9
cree: 2026-12-01
maj: 2026-12-07
livree:
---

## But

Trouver une information ou rejoindre le bon panneau sans parcourir tout le poste de conduite. L’opérateur peut chercher « palper » au clavier et arriver sur le réglage de la surface Z avant de décider de lancer le cycle.

## Inclus

- Ouvrir la palette avec ⌘K sur Mac ou Ctrl+K sur les autres plateformes. Donner le focus à la recherche, parcourir les résultats avec les flèches et rendre le focus à la fermeture par Échap. Une confirmation opérateur déjà ouverte garde la priorité.
- En modes Guidé et Expert, rechercher en français ou en anglais les panneaux, l’état de connexion, les alarmes et leurs motifs. Offrir la bascule des unités, du thème et de la langue, ainsi que la copie des coordonnées avec leur repère, leurs unités et leur provenance.
- Réserver au mode Expert les diagnostics V2xx et l’export JSON local. Montrer la dernière trame ST50 brute et ses champs décodés si elle a été collectée, la consigne de régime relue sur COM7 et l’état connu des huit emplacements du tampon. Indiquer la source et la date de chaque lecture ou son indisponibilité. L’export reprend ces valeurs, leur provenance et le mode réel ou simulé. Exclure les secrets et les chemins personnels.
- Distinguer les résultats « Ouvrir… » des actions immédiates. Pour un déplacement ciblé, une origine, un référencement, un palpage, la broche ou l’aspiration, Entrée révèle le panneau et place le focus sur son titre ou son premier réglage. L’opérateur y engage ensuite l’action avec les contrôles habituels.
- À l’ouverture, arrêter le jog maintenu et neutraliser les raccourcis de conduite pendant la saisie. En cours de programme, proposer uniquement la consultation, le diagnostic selon le mode et la Pause si elle est disponible. Les commandes directes Pause et Stop du poste restent accessibles.

## Hors périmètre

Console de commandes libres, lecture ou écriture arbitraire de registres, démarrage ou reprise depuis les résultats, création de raccourcis personnalisés et ajout d’un panneau de diagnostic permanent.

## Dépendances

- R-024 pour le poste et les instantanés du démon, R-038 et R-039 pour l’ouverture ciblée des panneaux et l’explication des blocages. [Gestion des panneaux](../../ui/src/lib/panelPrefs.svelte.ts)
- Utiliser les données déjà acquises par le pilote. Si un champ manque à l’instantané, transmettre la dernière observation disponible avec sa provenance. Ouvrir la palette ou exporter le rapport ne déclenche aucun échange USB supplémentaire. [Contrat du démon](../../crates/fabsbp-daemon/src/lib.rs)

## Critères d'acceptation

- En simulation, rechercher « palper », valider par Entrée puis maintenir la touche ouvre le panneau Z une seule fois. Le démon ne reçoit aucune commande de palpage, de mouvement, de zéro ou de sortie. Échap ferme la palette. Une recherche sans résultat laisse la machine dans le même état.
- Pendant un jog maintenu, ouvrir la palette demande l’arrêt de ce jog. Les flèches naviguent dans la liste et la fermeture ne relance aucun mouvement. Un changement vers l’état En cours ou Alarme pendant la recherche actualise les actions avant validation.
- Un même défaut est consultable en Guidé et en Expert. Les entrées ST50, COM7, tampon et export sont réservées au mode Expert. Une consigne COM7 est libellée comme telle. Une trame absente ou ancienne reste identifiable à l’écran et dans le JSON, sans valeur inventée.
- Pendant un programme simulé, la palette permet de demander une seule Pause. L’interface distingue la demande de la pause confirmée et Stop reste utilisable pendant l’ouverture de la palette.

## Vérifications de l'utilisateur

- En simulation, retrouver le palpage et une alarme au clavier en mode Guidé, puis passer en Expert et vérifier que le rapport exporté permet d’identifier la source et la fraîcheur des données.

Idée proposée le 1er décembre 2026 après M9.2.
