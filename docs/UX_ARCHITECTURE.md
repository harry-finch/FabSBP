# Architecture UX/UI — FabSBP (`M7B` / `R-027`)

> **Statut : Maquette `M7B` validée et livrée par l’utilisateur le 1er décembre 2026 (`A-011`, `A-012`, `R-027` → `livree`).**
> Les éléments dépendant du protocole filaire V2xx (`Position mesurée vs estimée`, `Surcharge d’avance live`) restent **explicitement marqués provisoires** jusqu’à l’arbitrage `M4.2` (`R-023`). Aucune capacité non prouvée n’est présentée comme acquise.

## 1. Hiérarchie des règles appliquées

1. **Sécurité et vérité machine (`controller-ux-ui`)** : asymétrie arrêt instantané (`40 px`, un clic, zéro modale) vs démarrage armé ; séparation stricte `XY référencé` / `X0` / `Y0` / `Z0 (Brut vs Plateau)` ; blocage automatique en cas de discordance entre la surface Z0 établie et la surface déclarée par le fichier `.sbp` ; verrouillage de la reprise directe si l’opérateur déplace la fraise pendant une pause ; `Espace` réservé uniquement à `Pause` et neutralisé dans tout champ texte ; arrêt immédiat du jog sur `window.blur` ; distinction visuelle *Position estimée (plan)* vs *Position mesurée*.
2. **Identité et densité d’atelier (`fab-design-system`)** : liseré `#38BDF8` (2 px), logo portique [ui/public/logo.svg](file:///Users/mugen/Documents/01_Projets/FabSBP/ui/public/logo.svg), thèmes sombre et clair à jetons CSS uniquement, `tabular-nums`, i18n FR/EN complet vérifié par TypeScript.
3. **Clarté cognitive et pédagogie visuelle (`ux-modern-expert`, `fab-technical-diagram`, `fab-illustration-system`)** : figure Hairline `gantry` à l’état vide, mode *Guidé* par défaut / *Expert* à la demande, 4 schémas vectoriels accessibles en un clic (`Axes 600 × 1200`, `Origine XY`, `Z Brut vs Plateau`, `Platine Z 3,2 mm`).
4. **Finition technique (`svelte-core-bestpractices`, `web-design-guidelines`)** : runes Svelte 5, `svelte-check` à 0 erreur / 0 avertissement d’accessibilité, contraste WCAG AA `>= 4.5:1`.

---

## 2. Disposition retenue et exigences opérateur intégrées

L’utilisateur a retenu la **Variante A — Cockpit Atelier 3 colonnes** (`A-011`) avec 5 exigences métier directement intégrées dans `ui/` et dans le profil machine [shopbot-prs-atelier.toml](file:///Users/mugen/Documents/01_Projets/FabSBP/profiles/shopbot-prs-atelier.toml) (rév. 3) :

1. **Plateau réel `X = 600 mm × Y = 1200 mm`** (orientation portrait 1:2, remplaçant le défaut générique `96 × 48"` lu dans `shopbot.ini`).
2. **Envoi de la fraise à des coordonnées précises (`X`, `Y`, `Z`)** ([GoToCoordinates.svelte](file:///Users/mugen/Documents/01_Projets/FabSBP/ui/src/components/GoToCoordinates.svelte)) : repère Travail ou Machine, option « Remonter à Z sécurité avant XY », contrôle de bornes `600 × 1200 × 152,4 mm`, **validation explicite obligatoire** (Entrée ou bouton — aucune frappe ne déclenche de mouvement, `Échap` annule).
3. **Définition manuelle séparée de `X0`, `Y0` et `Z0`** ([ManualZeroPanel.svelte](file:///Users/mugen/Documents/01_Projets/FabSBP/ui/src/components/ManualZeroPanel.svelte)) : jamais de bouton global « Zero All » ; `X0`, `Y0` et `Z0` restent indépendants, aux côtés du référencement `XY (IN2/IN3)` et du palpage Z `3,2 mm`.
4. **Choix explicite de la surface `Z0` (`Dessus du brut` vs `Plateau / martyr`) + indicateur permanent** : sélecteur dédié lors du `Z0`, indicateur permanent dans la colonne droite ([TrustStrip.svelte](file:///Users/mugen/Documents/01_Projets/FabSBP/ui/src/components/TrustStrip.svelte)) et **blocage de démarrage immédiat** si la surface `Z0` établie contredit `&PWZorigin` du fichier `.sbp`. Pour l’essai à vide M13 déverrouillé, la référence Z0 est établie en l’air. Le bouton Démarrer et le guide exigent sa confirmation et suivent les conditions du contrôleur réel. Le prévol de simulation s’applique au simulateur.
5. **Commandes manuelles Marche / Arrêt de l’aspiration et de la broche** : deux boutons côte à côte dans la colonne droite ([TrustStrip.svelte](file:///Users/mugen/Documents/01_Projets/FabSBP/ui/src/components/TrustStrip.svelte)) — aspiration (`OUT5` par défaut parmi les bornes libres `OUT5`–`OUT12`, avec option d’asservissement broche dans l’écran Profil) et broche (`OUT1`, **confirmation obligatoire à l’allumage**, coupure immédiate sans modale, et **strictement verrouillée en mode machine réelle jusqu’à `M15` / `LEVEL 7`**).

### Confirmations au poste de conduite

- **Palper Z.** Le choix « Dessus du brut » ou « Plateau / martyr » prépare la prochaine référence. L’opérateur confirme que la cale et la pince sont en place, puis indique la surface qu’il voit sous la fraise. Un écart avec la surface choisie bloque le palpage et le message nomme les deux surfaces. La position relative au matériau repose sur l’observation de l’opérateur. Si le choix contredit la préparation du fichier, la fenêtre indique la surface attendue. En mode essai à vide déverrouillé, cette dernière discordance est un avertissement. Pour établir un Z0 en l’air, utiliser le Z0 manuel.
- **Démarrer.** La fenêtre affiche le fichier et le mode de départ. Deux cases initialement décochées demandent de confirmer le port des lunettes et du casque antibruit, puis la proximité immédiate du bouton d’arrêt d’urgence. En mode machine réelle (`LEVEL 6` essai à vide), une troisième case obligatoire demande de confirmer que la clé de sécurité broche est sur `OFF` (le contrôleur V2xx ne remontant pas la position de cette clé matérielle ; en futur mode usinage `M15`/`M16`, cette case confirmera son armement sur `ON`). Échap ou Annuler abandonne la demande. Changer de fichier ou déplacer la fraise pendant la confirmation la rend caduque. Les commandes Pause et Stop restent immédiates. Une reprise ordinaire depuis une pause confirmée conserve son geste habituel.
- **Allumage manuel de la broche.** Le bouton **Broche** placé à côté d’**Aspiration** ouvre une confirmation exigeant trois cases initialement décochées (zone dégagée / pince serrée sans clé ni platine Z, lunettes et casque antibruit, arrêt d’urgence à portée). La coupure manuelle et `Stop` restent immédiats sans confirmation. En mode machine réelle `LEVEL 5`/`LEVEL 6`, le bouton reste verrouillé (`L7`) jusqu’à la qualification `M15`.

---

## 3. Les 7 scénarios interactifs couverts (`ui/`)

1. **État vide (`1. Vide`)** : figure Hairline `gantry` (`made('gantry')`) au repos + zone de chargement des 3 fichiers `.sbp` réels de l’atelier (`tr9.sbp`, `contour-1.sbp`, `trophee.sbp`).
2. **Profil machine (`2. Profil`)** : valeurs confirmées (`600 × 1200 × 152,4 mm`, `COM6`/`COM7`, HSD `18 000 tr/min`, platine `3,2 mm`), sélection de la sortie aspiration (`OUT5`–`OUT12`) et liste des 4 `placeholder` restants.
3. **Préparation guidée (`3. Préparation`)** : `XY Home`, `X0`, `Y0`, `Z0` (Brut vs Plateau), contrôle de concordance `.sbp`, envoi aux coordonnées, jog et accès aux 4 schémas techniques.
4. **Usinage nominal (`4. Usinage`)** : canevas `600 × 1200 mm` avec emprise réelle, trajet exécuté/restant, progression du plan, temps écoulé/restant, bascule honnête *Position estimée (plan)* vs *Position mesurée (si `M4.2`)*.
5. **Pause confirmée & intervention (`5. Pause`)** : arrêt confirmé à 64,2 % ; tout jog ou `Aller aux coordonnées` durant la pause déclenche le **verrou de reprise directe** et impose une étape « Préparer la ré-entrée sécurisée ».
6. **Reprise guidée (`6. Reprise`)** : dernier événement confirmé `E001890` (ligne `1942`), jalon sûr `R017` (recouvrement `5 mm`), 4 vérifications opérateur obligatoires avant ré-armement.
7. **Alarme bloquante (`7. Alarme`)** : coupure `IN4 (Stop)`, invalidation de confiance `X0`/`Y0`/`Z0`, arrêt aspiration, blocage démarrage et procédure d’acquittement.

---

## 4. Contrat d’états à exposer par le démon Rust (`M8` & `M9`)

Le démon `fabsbp-daemon` devra exposer via son flux IPC NDJSON ([ADR-0001](file:///Users/mugen/Documents/01_Projets/FabSBP/docs/adr/ADR-0001-isolation-demon-et-ipc.md)) les champs suivants pour alimenter directement cette interface :

- **`ProgramState`** : identifiant/SHA-256 du plan, nom du fichier, emprise XYZ (mm), surface Z déclarée (`stock_top` / `spoilboard`), Z sécurité, épaisseur brut, nombre d’événements, durée estimée.
- **`MachineState`** : coordonnées Machine & Travail (mm), **source de position (`measured` vs `plan_estimated`)**, confiances indépendantes (`xy_homed`, `x_origin_trusted`, `y_origin_trusted`, `z_ref_trusted`, `established_z_surface`), état broche HSD (`rpm`, `running`), état sorties (`OUT1`, `OUT4`, `dust_output_pin`, `dust_active`), état entrées (`IN1`–`IN5`), alarme active.
- **`JobSetupState`** : `ready_to_run`, liste des raisons bloquantes typées (`no_file`, `alarm_active`, `z_surface_mismatch`, `jogged_during_pause`, `recovery_checks_incomplete`, `origin_untrusted`).
- **`ExecutionState`** : cycle de vie (`idle`, `ready`, `running`, `pause_requested`, `paused`, `manual_intervention`, `resume_preparation`, `alarm`), progression du plan (%), temps écoulé / restant / en pause, événement courant & dernier jalon journal, surcharge d’avance (uniquement si confirmée en `M4.2`).
- **Commandes IPC dédiées** : `go_to_coordinates(frame, x, y, z, safe_z_first)`, `set_manual_zero(axis, surface_opt)`, `probe_z(surface)`, `home_xy()`, `set_dust_extraction(on)`, `jog_step` / `jog_hold_stop`, `start`, `pause`, `stop_abort`, `prepare_safe_reentry`, `resume_from_checkpoint(id, checks)`.
