---
id: A-005
type: fournir
titre: "Fournir les relevés atelier M1 (ShopBot, Windows SB3, USB macOS et fichiers .sbp)"
element: R-002
statut: fait
cree: 2026-11-29
par: agent
fait: 2026-12-01
---

Où : dossier docs/hardware/collecte-m1/ (à copier sur une clé USB pour le PC Windows + à utiliser sur ton Mac devant la machine). Quoi faire : suivre les 4 étapes du guide docs/hardware/collecte-m1/README.md (~15 min, 100 % passif LEVEL 0, broche coupée) : (1) 5 photos armoire/carte V2xx/bornier/VFD/platine Z + mesure épaisseur platine Z, (2) lancer collecte-windows-sb3.ps1 sur le PC Windows et glisser 3 à 5 fichiers .sbp réels dans resultat-windows-sb3/05-corpus-sbp/, (3) brancher brièvement le câble USB sur le Mac (sans ouvrir aucun port) et lancer ./docs/hardware/collecte-m1/collecte-macos-usb.sh, (4) rebrancher immédiatement sur le PC Windows et confirmer le fonctionnement nominal de SB3. Quoi répondre : déposer resultat-windows-sb3/, resultat-macos-usb.txt et les photos dans docs/hardware/collecte-m1/ (ignorés par Git), remplir FICHE_RELEVE_ATELIER.md, puis confirmer ici que les relevés sont prêts et que SB3 fonctionne nominalement sur Windows.

## Réponse

Collecte atelier complète déposée dans docs/hardware/collecte-m1/ (photos, export Windows SB3 3.8.42, trace USB macOS, 3 fichiers .sbp VCarve réels, retour nominal SB3 vérifié, platine Z amendée à 3.2 mm).
