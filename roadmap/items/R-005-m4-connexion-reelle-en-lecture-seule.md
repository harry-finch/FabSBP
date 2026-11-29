---
id: R-005
titre: "M4.1 — Connexion réelle en lecture seule"
resume: "Connecter FabSBP depuis macOS uniquement pour des requêtes dont l’innocuité et le caractère de lecture seule sont prouvés."
statut: idee
jalon: M4
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## Cadrage et prérequis

- Établir depuis le Mac de test la première connexion réelle au contrôleur V2xx, uniquement pour des requêtes dont le caractère strictement passif / lecture seule a été démontré en `M2` et testé en `M3`.
- Vérifier que l’ouverture et la fermeture du lien USB depuis macOS ne provoquent aucun mouvement, aucun basculement de sortie ni aucune altération empêchant le retour immédiat au PC Windows SB3.
- Bloquer la mise en veille système/USB pendant la session connectée.
- Niveau 2 (lecture seule en direct) ; chaque requête sortante exige une preuve documentée préalable.

## Source et état

Source : [FABSBP_MASTER_PROMPT_v1.2.md](../../FABSBP_MASTER_PROMPT_v1.2.md), section M4. Élément en statut `idee`, à spécifier après `M2` et `M3`.
