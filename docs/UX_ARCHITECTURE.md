# Architecture UX/UI — FabSBP (`M7B` / `R-027`)

> **Statut : Ouverture `M7B` — Comparaison des 2 variantes d’agencement en cours de décision utilisateur (`A-011`).**
> Les éléments dépendant du protocole filaire V2xx (`Position mesurée vs estimée`, `Surcharge d’avance live`) sont **explicitement marqués provisoires** dans l’attente de l’arbitrage `M4.2` (`R-023`). Aucune capacité non prouvée n’est présentée comme acquise.

## 1. Hiérarchie des règles appliquées

Conformément à [AGENTS.md](file:///Users/mugen/Documents/01_Projets/FabSBP/AGENTS.md) et à la skill `controller-ux-ui`, toute tension entre règles est tranchée dans l’ordre strict :

1. **Sécurité et vérité machine (`controller-ux-ui`)** : asymétrie arrêt instantané (`>= 40 px`, un clic, zéro modale) vs démarrage armé ; séparation stricte `XY référencé` / `Origine XY` / `Référence Z` ; `Espace` réservé uniquement à `Pause` et neutralisé dans tout champ texte ; arrêt immédiat du jog sur `window.blur` ; distinction honnête *Position estimée (plan)* vs *Position mesurée*.
2. **Identité et densité d’atelier (`fab-design-system`)** : liseré d’identité `#38BDF8` (2 px), thèmes sombre et clair à jetons CSS uniquement (aucune couleur en dur), contrôles de propriétés 28 px, `tabular-nums` sur toutes les cotes/temps, i18n FR/EN complet vérifié par TypeScript.
3. **Clarté cognitive et pédagogie visuelle (`ux-modern-expert` + `fab-technical-diagram`)** : divulgation progressive *Guidé* par défaut / *Expert* à la demande, schémas vectoriels sans ambiguïté (prévus en phase 2 de `M7B` dès la disposition choisie).
4. **Finition technique (`svelte-core-bestpractices` + `web-design-guidelines`)** : runes Svelte 5, `svelte-check` à 0 erreur / 0 avertissement d’accessibilité, contraste WCAG AA `>= 4.5:1`.

---

## 2. Diagnostic préalable des frictions cognitives (`ux-modern-expert`)

Avant la conception des variantes, 5 risques ergonomiques majeurs sur la ShopBot PRS 96×48 ont été identifiés :

| # | Friction / risque atelier | Cause fréquente | Remède imposé dans FabSBP |
| --- | --- | --- | --- |
| 1 | **Plongée dans le martyr ou perte d’origine** | Fusion des zéros (« Zero All ») alors que la ShopBot possède des fins de course **XY uniquement** (`IN2`/`IN3`), pas de fin de course Z, une platine Z `3,2 mm` (`IN1`) et des `.sbp` VCarve tantôt `StockTop` tantôt `Spoilboard`. | 3 pastilles de confiance indépendantes (`XY référencé`, `Origine XY`, `Référence Z`), boutons séparés, rappel explicite de la référence Z déclarée par le fichier `.sbp`. |
| 2 | **Temps de réaction perdu sous stress** | `Pause` et `Stop` noyés dans des boutons de 28 px ou derrière une confirmation. | Îlot d’arrêt épinglé, isolé, hauteur `40 px`, un clic sans modale, note explicite « Arrêt logiciel ≠ E-Stop physique ». |
| 3 | **Surcharge cognitive pour un utilisateur occasionnel** | Affichage permanent de journaux série, trames brutes, codes `C2`/`C3`/`C6`/`C7` et bits d’E/S. | Mode **Guidé** par défaut (français concret + infobulles expliquant rôle et conséquence physique) ; bascule **Expert** à la demande (lecture seule). |
| 4 | **Fausse confiance sur la télémétrie** | Pointeur outil animé sans dire s’il provient du contrôleur ou d’une estimation du plan. | Traitement visuel distinct : marqueur creux pointillé + badge `Position estimée (plan)` vs marqueur plein `Position mesurée (V2xx)` (conditionné à `M4.2`). |
| 5 | **Pièges clavier d’une WebView bureau** | Réactivation d’un bouton `Démarrer` avec `Espace` ou mouvement continu bloqué si la fenêtre perd le focus. | `blur()` systématique après `Démarrer`, `Espace` câblé uniquement sur `Pause`, neutralisation totale dans les `<input>`, coupure jog sur `window.blur`. |

---

## 3. Les 2 variantes d’agencement soumises au choix utilisateur

Les deux variantes sont **manipulables en direct** dans `ui/` (`cd ui && npm run dev`, touche `V` ou sélecteur en haut pour basculer instantanément en sombre/clair, FR/EN, `Prêt / Usinage / Pause / Alarme`).

### Variante A — « Cockpit Atelier 3 colonnes » (fidèle Fab classic)

- **Colonne gauche (`296 px`)** : parcours séquentiel numéroté (`1. Programme OpenSBP`, `2. Préparation XY & Z`, `3. Déplacements manuels`).
- **Centre (`1fr`)** : canevas trajectoire ShopBot PRS `2438 × 1219 mm` + bandeau de progression du plan en bas.
- **Colonne droite (`316 px`)** : **îlot `Pause` / `Stop` / `Démarrer` épinglé tout en haut (hors scroll)**, suivi des coordonnées Travail/Machine, des 3 badges de confiance + broche HSD, et des messages / bloc Expert.
- **Forces** : cohérence immédiate avec FabSpeed / FabVents ; toutes les commandes (préparation + jog) visibles sans changer d’onglet ; grande hauteur pour le canevas.
- **Compromis** : le canevas est légèrement moins large pour une table de ratio 2:1 (`96 × 48`) ; l’œil regarde à droite pour `Pause`/`Stop` et les coordonnées.

### Variante B — « Pupitre Panoramique + Bandeau fixe d’état & sécurité »

- **Bandeau supérieur permanent (sous l’AppBar)** : à gauche **Coordonnées Travail + Machine (`tabular-nums`)**, au centre **pastilles de confiance XY/Z + broche HSD**, à droite **îlot `Pause` / `Stop` / `Démarrer` (`40 px`)** — tout ce qui est vital pendant l’usinage reste dans une seule ligne de regard au-dessus de la trajectoire.
- **Colonne gauche unique (`304 px`) à 3 onglets contextuels** : `Préparer` | `Piloter` | `Expert`.
- **Zone principale (`1fr`, ~75 % de la largeur)** : grand canevas panoramique adapté au format `2438 × 1219 mm` + bandeau de progression du plan.
- **Forces** : canevas beaucoup plus généreux pour visualiser une grande plaque ShopBot ; lecture simultanée du pointeur outil, des coordonnées et de `Pause`/`Stop` sans balayer toute la largeur ; zéro encombrement latéral.
- **Compromis** : nécessite un clic d’onglet (`Préparer` ↔ `Piloter`) pour basculer entre mise en origine et jog.

---

## 4. Suite de `M7B` après ton choix (`A-011`)

Dès que tu auras choisi **Variante A**, **Variante B** (ou un panachage précis) :
1. Implémentation complète des **7 scénarios interactifs** dans la disposition retenue : (1) état vide Hairline + ouverture `.sbp`, (2) assistant initial `MachineProfile`, (3) préparation guidée XY/Z, (4) usinage nominal, (5) pause confirmée & intervention manuelle exigeant un plan de reprise, (6) reprise guidée après coupure/incident, (7) alarme bloquante.
2. Intégration des **4 schémas techniques vectoriels** (`fab-technical-diagram`, sombre + clair) : axes portique X/Y/Z, origine XY (coin brut vs butée fixe), référence Z (dessus brut vs martyr), mise en place de la platine Z `3,2 mm`.
3. Verrouillage final du contrat d’états avec les décisions réelles de `M4.2` (`R-023`) pour alimenter `M8` et `M9`.
