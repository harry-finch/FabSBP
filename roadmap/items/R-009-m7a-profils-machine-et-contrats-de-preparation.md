---
id: R-009
titre: "M7A — Profils machine et contrats de préparation"
resume: "Définir hors ligne MachineProfile et les exigences de préparation, avec séparation des origines XY et de la référence Z."
statut: specifiee
jalon: M7A
cree: 2026-11-29
maj: 2026-11-29
livree:
---
## But

Fournir hors ligne un format TOML versionné de `MachineProfile` et les contrats `JobSetupRequirements` / `JobSetupState` pour décrire fidèlement la ShopBot PRS de l’atelier une seule fois et vérifier de façon stricte si la machine est prête avant chaque tâche. Ce modèle sépare référencement XY, origine travail XY et référence Z sans jamais permettre à une case cochée de simuler une confiance physique absente.

## Inclus

- Schéma TOML versionné de `MachineProfile` distinguant : (1) le sous-ensemble portable des capacités exportable en JSON vers FabCAM (enveloppe XYZ, plafonds d’avance, capacités broche VFD), (2) la configuration d’atelier propre à FabSBP (référencement **par axe** modélisant des fins de course présents sur `X` et `Y` uniquement et absents sur `Z`, platine de palpage Z avec épaisseur et entrée dédiée, électrobroche VFD, asservissement d’aspiration copeaux sur entrée/sortie contrôleur configurable et désactivable tant qu’il n’est pas câblé, position de stationnement), et (3) la politique de préparation guidée et d’actions structurées avant/après tâche.
- Cycle de vie du profil (`Draft`, `Configured`, `SoftwareValidated`, `PhysicallyValidated`) interdisant tout passage à `SoftwareValidated` ou `PhysicallyValidated` tant qu’un champ requis porte un marqueur provisoire (`placeholder`) ou qu’aucun essai matériel supervisé n’est référencé.
- Modèles `JobSetupRequirements` et `JobSetupState` évaluant séparément la confiance du référencement XY, de l’origine travail XY, de la référence Z (surface brut vs martyr, pose manuelle vs platine Z) et des vérifications outil/bridage/aspiration à partir de `MachineState`.
- Règles déterministes d’invalidation de la confiance (perte USB, arrêt d’urgence, coupure d’alimentation, déplacement non maîtrisé, changement d’outil ou révision du profil) et modèle de dérogation ponctuelle par tâche ne modifiant jamais le fichier TOML du profil de base.
- Profil de référence `profiles/shopbot-prs-atelier.toml` décrivant la ShopBot PRS (~2011 : broche VFD, fins de course XY seuls, platine Z, asservissement d’aspiration prévu) avec marquage explicite `placeholder` sur les valeurs physiques en attente de confirmation par `M1`.

## Hors périmètre

- Toute commande réelle ou simulée de référencement XY, de palpage Z, d’électrobroche VFD ou d’aspiration (`M8`, `M12.2`, `M15`).
- L’assistant graphique de création et l’éditeur visuel de séquences (`R-025` en `M9.3` et `R-012` en `M9A`).
- Le format de fichier ou d’enveloppe des métadonnées produites par FabCAM (`R-013` en `M9B`).

## Dépendances

- `R-022` (`M3.1` — socle du workspace Rust) ; les cotes et numéros d’entrées/sorties réels viendront de `R-002` (`M1`), représentés d’ici là par des valeurs `placeholder` explicites.

## Critères d'acceptation

- La sérialisation/désérialisation TOML d’un `MachineProfile` et l’export JSON de son sous-ensemble portable sont déterministes de bout en bout (`cargo test`).
- Toute incohérence (limites invalides, exigence d’un référencement capteur sur `Z` alors que le profil déclare des fins de course sur `XY` uniquement, palpage Z requis sans platine configurée, ou promotion d’un profil contenant encore des `placeholder`) est rejetée avec un diagnostic précis.
- `JobSetupState` refuse l’état « prêt » tant que les preuves correspondantes dans `MachineState` manquent ou ont été invalidées, et une dérogation par tâche laisse le profil sur disque inchangé.

## Vérifications de l'utilisateur

- Relire et valider le profil témoin `profiles/shopbot-prs-atelier.toml` (broche VFD, fins de course XY seuls, platine Z, futur asservissement d’aspiration) ainsi que les cas d’invalidation de préparation.
