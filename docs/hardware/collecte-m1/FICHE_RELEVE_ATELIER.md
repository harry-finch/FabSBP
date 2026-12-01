# Fiche de relevé atelier — ShopBot PRS (`M1`)

Date du relevé : 2026-12-01

## 1. Machine & armoire (visuel / mesures)

- Modèle exact lu sur la plaque (PRS Standard / PRS Alpha / autre) : ShopBot PRS Standard 96×48 (`PRSS052016I2SCB04414`, mai 2016)
- Numéro de série machine (facultatif) : `PRSS052016I2SCB04414` (Control Box)
- Course utile approximative de la table (X × Y × Z en mm) : `2438.4 × 1219.2 × 152.4 mm` (`shopbot.ini` `VP`)
- Référence et révision gravées sur la carte contrôleur V2xx : `SHOPBOT TOOLS, INC P/N 00249`
- Étiquette / version firmware visible sur la carte ou dans SB3 (sans requête custom) : `222`
- Modèle exact du variateur VFD de la broche : broche `HSD AT/MT 1073-070` (`220 V`, `300 Hz`, `18000 rpm`, `1.7 kW`, `7.5 A`), lien USB `SpindleControl` (`COM7`)
- Épaisseur mesurée de la platine de palpage Z (en mm, au pied à coulisse) : `3.2 mm` (relevé initial arrondi à `3 mm`, amendé à `3.2 mm`, cohérent avec `&my_ZzeroThickness = 3.2`)
- Notes câblage entrées/sorties observées (fins de course X/Y, platine Z, E-Stop, VFD) : `IN1`=Z-plate, `IN2`=Prox X (NC), `IN3`=Prox Y (NC), `IN4`=Stop, `IN5`=fil rouge câblé (rôle à confirmer), `OUT1`=Spindle 1, `OUT4`=activé avec broche (`SO,4,1`)
- Photos prises et rangées dans `docs/hardware/collecte-m1/photos/` : `[X] Oui`

## 2. Poste Windows dédié SB3

- Script `collecte-windows-sb3.ps1` exécuté sans erreur : `[ ] Oui` / `[ ] Secours manuel`
- Version exacte de SB3 affichée dans l’application : 3.8.42
- Port COM / nom contrôleur visible dans Windows ou SB3 :
- 3 à 5 fichiers `.sbp` réels copiés dans `resultat-windows-sb3/05-corpus-sbp/` : `[X] Oui`
  - Post-processeur(s) / logiciels FAO ayant généré ces fichiers `.sbp` : VCarve
  - Control Box Serial Number : PRSS052016I2S
  - Control Box Firmware version : 222
  - Port Number : 6
  

## 3. Énumération USB passive sur Mac

- Câble branché sur le Mac avec broche coupée, aucun logiciel série ouvert : `[X] Oui`
- Script `./collecte-macos-usb.sh` exécuté (`resultat-macos-usb.txt` généré) : `[X] Oui`
- Un fichier `/dev/cu.usbserial-*` est-il apparu spontanément sur macOS ? `[ ] Oui` / `[ ] Non` / `[X] À vérifier dans le fichier`

## 4. Contrôle de retour nominal sur le PC Windows SB3

- Câble USB rebranché sur le PC Windows : `[X] Oui`
- SB3 lancé et contrôleur reconnu normalement (sans erreur) : `[X] Oui`
- Remarques ou anomalies éventuelles :
