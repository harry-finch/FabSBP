---
id: R-025
titre: "M9.3 — Assistant initial et inspecteur de profil machine"
resume: "Guider la création et la modification d’un MachineProfile TOML dans l’app bureau sans formulaire intimidant, avec schémas techniques et résumé de préparation."
statut: livree
jalon: M9
cree: 2026-11-29
maj: 2026-12-02
livree: 2026-12-02
---
## But

Permettre à l’opérateur de créer, sélectionner, inspecter et ajuster son `MachineProfile` (dimensions `600 × 1200 mm`, fins de course XY seuls, platine Z `3,2 mm`, broche VFD `COM7`, sortie aspiration `OUT5`–`OUT12`) directement depuis l’application bureau sans jamais devoir éditer un fichier TOML à la main, tout en visualisant clairement les valeurs `confirmed` face aux champs encore `placeholder`.

## Inclus

- Assistant guidé de création initiale de profil en étapes courtes (tuiles de choix visuelles, divulgation conditionnelle, zéro formulaire géant) illustré par les schémas techniques vectoriels (`fab-technical-diagram` : axes `600 × 1200`, fins de course XY, platine Z `3,2 mm`).
- Sélecteur de profil et inspecteur compact au quotidien affichant l’état de validation (`Draft` / `SoftwareValidated` / `PhysicalValidated`), la liste explicite des champs `placeholder` restants et la sauvegarde versionnée en TOML via le démon (`fabsbp-profile`).
- Résumé permanent de l’état de préparation (`JobSetupState`) relié au profil actif (exigences d’origine XY, référence Z, surface Z, outil, bridage, aspiration) et gestion des surcharges temporaires de tâche (`JobSetupOverride`) sans jamais altérer le profil de base.
- Refus visuel explicite si une valeur saisie est incohérente (bornes négatives, palpage Z requis sans platine, promotion vers `PhysicalValidated` alors qu’il reste des `placeholder`).

## Hors périmètre

- Aucune promotion automatique d’un profil vers `PhysicalValidated` sans preuve matérielle opérateur.
- L’exécution pas-à-pas des séquences avant/après tâche (`R-012`) et le pilotage matériel réel (`M12`+).

## Dépendances

- `R-009` (`M7A` profil TOML et règles de validation) et `R-011` (`M9.1` coquille Tauri + IPC démon).

## Critères d'acceptation

- Parcourir l’assistant initial produit un fichier `.toml` valide qui passe `fabsbp profile validate` et se recharge identiquement après redémarrage.
- Modifier un paramètre dans l’inspecteur (ex. sortie aspiration `OUT5` → `OUT6` ou épaisseur platine Z) met à jour la révision du profil, bloque toute valeur invalide avec un message clair et distingue visuellement `confirmed` et `placeholder`.
- Appliquer une surcharge ponctuelle de tâche (`JobSetupOverride`, ex. `Spoilboard` pour un job) ne modifie jamais le fichier `MachineProfile` de base.
- `npm run check`, `npm run build` et `cargo test --workspace` passent sans erreur.

## Vérifications de l'utilisateur

- Tester la création d’un profil via l’assistant, inspecter le profil `shopbot-prs-atelier.toml`, modifier un réglage puis vérifier que les champs `placeholder` et les refus d’erreurs sont immédiatement compréhensibles.
