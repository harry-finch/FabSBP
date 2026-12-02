---
id: A-022
type: tester
titre: "Tester l'assistant initial et l'inspecteur de profil machine (M9.3)"
element: R-025
statut: fait
cree: 2026-12-02
par: agent
fait: 2026-12-02
---

Redémarrer le démon compilé puis lancer l'application bureau macOS :
  pkill -f fabsbp-daemon || true
  cargo build -p fabsbp-daemon --bin fabsbp-daemon && cd ui && npm run tauri dev
À vérifier :
1. Cliquer sur le chip Profil (barre supérieure) ou le bouton « Profil » dans le panneau de confiance pour ouvrir l'inspecteur sur shopbot-prs-atelier.toml (rév. 3, 4 champs provisoires).
2. Tester un refus de validation immédiat : essayer de passer le cycle en « Validé logiciel » alors qu'il reste des placeholders (erreur PROF-008) ou mettre X max à -10 (PROF-003) -> bouton Enregistrer bloqué.
3. Cliquer sur « + Nouvel assistant » et parcourir les 5 étapes (tuiles + schémas techniques axes / platine Z / Z0) pour créer un profil de test (.toml), vérifier qu'il apparaît dans la liste et passe 'cargo run -p fabsbp-cli -- profile validate profiles/<id>.toml'.
4. Modifier un réglage (ex. sortie aspiration OUT5 -> OUT6) puis enregistrer -> la révision s'incrémente proprement.
5. Tester la « Surcharge ponctuelle de tâche (JobSetupOverride) » (ex. forcer Plateau / martyr pour le job courant) -> le badge « Surcharge job » apparaît dans le panneau de confiance sans jamais modifier le fichier .toml sur disque.
