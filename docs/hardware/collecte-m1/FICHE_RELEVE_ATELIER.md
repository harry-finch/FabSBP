# Fiche de relevé atelier — ShopBot PRS (`M1`)

Date du relevé : ____-__-__

## 1. Machine & armoire (visuel / mesures)

- Modèle exact lu sur la plaque (PRS Standard / PRS Alpha / autre) :
- Numéro de série machine (facultatif) :
- Course utile approximative de la table (X × Y × Z en mm) :
- Référence et révision gravées sur la carte contrôleur V2xx :
- Étiquette / version firmware visible sur la carte ou dans SB3 (sans requête custom) :
- Modèle exact du variateur VFD de la broche :
- Épaisseur mesurée de la platine de palpage Z (en mm, au pied à coulisse) :
- Notes câblage entrées/sorties observées (fins de course X/Y, platine Z, E-Stop, VFD) :
- Photos prises et rangées dans `docs/hardware/collecte-m1/photos/` : `[ ] Oui`

## 2. Poste Windows dédié SB3

- Script `collecte-windows-sb3.ps1` exécuté sans erreur : `[ ] Oui` / `[ ] Secours manuel`
- Version exacte de SB3 affichée dans l’application :
- Port COM / nom contrôleur visible dans Windows ou SB3 :
- 3 à 5 fichiers `.sbp` réels copiés dans `resultat-windows-sb3/05-corpus-sbp/` : `[ ] Oui`
  - Post-processeur(s) / logiciels FAO ayant généré ces fichiers `.sbp` :

## 3. Énumération USB passive sur Mac

- Câble branché sur le Mac avec broche coupée, aucun logiciel série ouvert : `[ ] Oui`
- Script `./collecte-macos-usb.sh` exécuté (`resultat-macos-usb.txt` généré) : `[ ] Oui`
- Un fichier `/dev/cu.usbserial-*` est-il apparu spontanément sur macOS ? `[ ] Oui` / `[ ] Non` / `[ ] À vérifier dans le fichier`

## 4. Contrôle de retour nominal sur le PC Windows SB3

- Câble USB rebranché sur le PC Windows : `[ ] Oui`
- SB3 lancé et contrôleur reconnu normalement (sans erreur) : `[ ] Oui`
- Remarques ou anomalies éventuelles :
