---
id: A-037
type: tester
titre: "Essayer le jog mobile par pas/maintien et la reprise de main au poste (R-031)"
element: R-031
statut: a-faire
cree: 2026-12-07
par: agent
fait:
---

Sur le Wi-Fi de l’atelier avec le simulateur (cd ui && npm run tauri dev), ouvrir « Télécommande » dans la barre supérieure et activer une session HTTPS. Si nécessaire, exporter le certificat racine d’atelier (.pem) pour l’approuver sur le téléphone ou la tablette, puis ouvrir l’URL HTTPS locale et saisir le mot de passe temporaire affiché au poste. Tester le jog X/Y/Z en mode Pas puis en mode Continu (appui maintenu), verrouiller l’écran du mobile pendant un maintien et vérifier que le déplacement s’arrête dès l’expiration du bail sans repartir au déverrouillage. Reprendre ensuite la main depuis le poste (ou révoquer l’appareil) et vérifier que le poste et le mobile indiquent tous deux le changement de maîtrise. Répondre avec vos observations sur la fluidité et les deux affichages.
