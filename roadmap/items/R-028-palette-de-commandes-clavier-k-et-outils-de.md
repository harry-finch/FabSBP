---
id: R-028
titre: "Palette de commandes clavier (⌘K) et outils de debug"
resume: "Ajouter une palette clavier (⌘K) pour la navigation rapide, le diagnostic temps réel (ST50, COM7, tampon, export) et l’accès sécurisé aux panneaux machine sans exécution physique aveugle."
statut: idee
jalon: M9
cree: 2026-12-01
maj: 2026-12-01
livree:
---


## Pistes et garde-fous CNC

- **Exécution immédiate sur `Entrée` uniquement pour les actions 100 % sûres** : navigation, bascule `mm`/pouces, thème, FR/EN, ouverture de panneau, copie des coordonnées, lecture diagnostic (`ST50` brut, RPM `COM7` `FC 0x03`, état tampon `8` emplacements, export rapport JSON).
- **Jamais d’exécution physique aveugle sur recherche floue** : les commandes physiques ou destructives (`GoToCoordinates`, `X0/Y0/Z0`, référencement XY, palpage Z, broche, aspiration) ouvrent et focalisent le panneau dédié avec sa confirmation explicite.
- **Verrouillage contextuel & autorité** : l’ouverture de la palette neutralise tout jog en cours ; pendant un usinage actif (`Running`), seules les actions lecture seule / diagnostic / Pause sont accessibles ; toutes les commandes respectent strictement le niveau d’autorité actif du démon (aucun envoi d’octets bruts arbitraires).

Idée proposée par l’utilisateur le 1er décembre 2026 ; à spécifier plus tard (après `M9.2`).
