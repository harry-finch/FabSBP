# Protocole d’essai matériel `M11` (`R-015`) — Mouvements mono-axes strictement bornés

> **Autorité matérielle maximale :** `LEVEL 4 — CONSTRAINED MOTION` (uniquement après validation de `M10` et accord explicite opérateur).
> **Interdictions absolues en `M11` :**
> - **Zéro commande de sortie `0xF0`** (broche, aspiration, auxiliaires strictement OFF, `OUT == 0x00` vérifié avant, pendant et après).
> - **Zéro commande multi-axes** (un seul axe `X`, `Y` ou `Z` par commande).
> - **Course maximale en dur : `5,0 mm`** (`0,1..=5,0 mm`) et **vitesse bornée : `3,5..=10,0 mm/s`** (`5,0 mm/s` recommandé).
> - **Zéro prise de passe matière** (aucune fraise montée).

---

## 1. Pré-contrôle sécurité opérateur (obligatoire avant le premier mouvement)

1. **Clé broche strictement sur `OFF`** et **aucune fraise** dans le porte-outil.
2. **Armoire moteurs alimentée** (bouton Stop rouge relâché — `IN4` inactif) afin que les moteurs pas-à-pas puissent répondre aux impulsions.
3. **Portique et axe Z largement dégagés** au milieu du plateau (au moins `50 mm` de marge libre dans toutes les directions).
4. **Bouton d’arrêt d’urgence physique à portée immédiate de la main** pendant chaque essai.
5. **Contrôle logiciel fail-closed préalable** : la commande échoue avant d’ouvrir l’USB si `--live-constrained-motion` manque, si `--yes` manque, si `|distance_mm| > 5.0` ou si `speed_mm_s` sort de `3.5..=10.0`.

---

## 2. Séquence d’essai pas-à-pas

Tous les essais utilisent la journalisation durable JSONL (`--log /tmp/fabsbp-m11.jsonl` ou chemin choisi) et la vitesse douce **`5.0 mm/s`**.

### Étape A — Axe X (`72,183661 pas/mm`)
1. `+1,0 mm` (`+72 pas`) : `fabsbp probe constrained-motion --live-constrained-motion --yes --axis x --distance-mm 1.0 --speed-mm-s 5.0`
   - Vérifier le sens physique (`+X`), le son régulier, `exact ±0 pas = true`, `OUT = 0x00`.
2. `-1,0 mm` (`-72 pas`) : retour exact au compteur initial.
3. `+5,0 mm` (`+361 pas`) : vérifier visuellement / au réglet une course d’environ `5 mm`.
4. `-5,0 mm` (`-361 pas`) : retour exact au compteur initial.

### Étape B — Axe Y (`72,183661 pas/mm`)
1. `+1,0 mm` (`+72 pas`), `-1,0 mm` (`-72 pas`), `+5,0 mm` (`+361 pas`), `-5,0 mm` (`-361 pas`).
   - Vérifier le sens physique (`+Y`), la course de `5 mm`, `exact ±0 pas = true`, `OUT = 0x00`.

### Étape C — Axe Z (`90,229567 pas/mm`, **MONTÉE `+Z` EN PREMIER !**)
1. **`+1,0 mm` (`+90 pas`, VERS LE HAUT)** en premier impérativement ! Confirmer visuellement que l’axe Z **monte** bien.
2. `-1,0 mm` (`-90 pas`), `+5,0 mm` (`+451 pas`), `-5,0 mm` (`-451 pas`).
   - Vérifier la course de `5 mm`, `exact ±0 pas = true`, `OUT = 0x00`.

### Étape D — Arrêt contrôlé volontaire (`0x78` en cours de trajet)
1. `fabsbp probe constrained-motion --live-constrained-motion --yes --axis x --distance-mm 5.0 --speed-mm-s 5.0 --controlled-stop`
   - Vérifier que le mouvement décélère proprement et s’arrête à mi-course (~`2,8 mm`, `< 5,0 mm`), sans erreur de somme de contrôle, avec réconciliation `ST50` exacte (`±0 pas`) et retour à l’état repos (`ST50[3..5] = 00 00 00`).
2. Ramener l’axe X à son point initial si souhaité.

### Étape E — Retour nominal Windows SB3
1. Fermer proprement la session (`IFC_ENABLE = 0` automatique).
2. Rebrancher les câbles USB sur le PC Windows et vérifier le retour nominal de ShopBot 3 (`SB3`).

---

## 3. Critères d’acceptation `M11` (`R-015`) — Résultats réels du `2026-12-03`

- [x] Sens physique vérifié sur `X`, `Y`, `Z` (`+Z` confirmé vers le haut en premier).
- [x] Amplitude `1 mm` et `5 mm` cohérente avec la mesure physique et exacte à **`±0 pas`** sur `ST50` (`X ±1/±5 mm`, `Y ±5 mm`, `Z ±5 mm` à `5,0 mm/s`, `1001–1007 ms` pour `5 mm`).
- [x] Arrêt contrôlé (`--controlled-stop`) propre, raccourci (`+205 pas` = `+2,840 mm < 5,0 mm`, `585 ms`) et exactement réconcilié (`±0 pas`), suivi du retour exact à `[0, 0, 0]`.
- [x] `OUT == 0x00` vérifié en continu sur les 9 essais (zéro activation broche ou auxiliaire).
- [ ] Retour nominal sous Windows SB3 à confirmer par l’opérateur en fin de séance atelier macOS.
