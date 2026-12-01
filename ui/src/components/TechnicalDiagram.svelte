<script lang="ts">
  // 4 schémas techniques vectoriels (skill fab-technical-diagram) adaptés aux
  // thèmes sombre et clair via les jetons app.css uniquement.
  // Modes : 'axes' (portique 600x1200), 'xy_origin' (coin brut vs butée fixe),
  // 'z_reference' (dessus du brut vs plateau/martyr), 'z_plate' (platine 3,2 mm).
  import type { ZSurface } from '../lib/mockMachine.svelte';

  export type DiagramKind = 'axes' | 'xy_origin' | 'z_reference' | 'z_plate';

  let {
    kind,
    activeZSurface = 'spoilboard',
    declaredZSurface = 'spoilboard',
  }: {
    kind: DiagramKind;
    activeZSurface?: ZSurface;
    declaredZSurface?: ZSurface;
  } = $props();

  const zMismatch = $derived(activeZSurface !== declaredZSurface);
</script>

<figure class="diagram">
  {#if kind === 'axes'}
    <svg viewBox="0 0 420 230" role="img" aria-label="Repère des axes ShopBot PRS 600 × 1200 mm">
      <title>Axes ShopBot PRS 600 × 1200 mm et fins de course XY</title>
      <!-- Plateau 600 x 1200 en vue de dessus -->
      <rect x="46" y="24" width="110" height="176" rx="3" class="solid-table" />
      <text x="101" y="114" text-anchor="middle" class="lbl-muted">Plateau utile</text>
      <text x="101" y="130" text-anchor="middle" class="lbl-strong">600 × 1200 mm</text>
      <!-- Cote X = 600 -->
      <line x1="46" y1="212" x2="156" y2="212" class="dim" />
      <text x="101" y="225" text-anchor="middle" class="lbl-dim">+X (600 mm)</text>
      <!-- Cote Y = 1200 -->
      <line x1="28" y1="200" x2="28" y2="24" class="dim" />
      <text x="18" y="112" text-anchor="middle" transform="rotate(-90 18 112)" class="lbl-dim">+Y (1200 mm)</text>
      <!-- Fins de course IN2 (X) et IN3 (Y) -->
      <rect x="41" y="195" width="10" height="10" class="mark-ok" />
      <text x="60" y="192" class="lbl-ok">M0 · IN2 (X) + IN3 (Y)</text>

      <!-- Coupe latérale axe Z -->
      <rect x="235" y="168" width="150" height="16" rx="2" class="solid-table" />
      <text x="310" y="180" text-anchor="middle" class="lbl-muted">Plateau / martyr</text>
      <!-- Broche -->
      <rect x="292" y="48" width="36" height="58" rx="3" class="solid-spindle" />
      <path d="M306 106 L314 106 L312 134 L308 134 Z" class="solid-tool" />
      <!-- Flèches +Z / -Z -->
      <line x1="354" y1="54" x2="354" y2="132" class="arrow-accent" />
      <path d="M349 62 L354 52 L359 62" class="arrow-head" />
      <path d="M349 124 L354 134 L359 124" class="arrow-head" />
      <text x="364" y="62" class="lbl-strong">+Z (haut)</text>
      <text x="364" y="132" class="lbl-warn">-Z (bas)</text>
      <text x="310" y="34" text-anchor="middle" class="lbl-warn">Aucun capteur fin de course Z</text>
      <text x="310" y="205" text-anchor="middle" class="lbl-muted">Course Z utile : 152,4 mm</text>
    </svg>
  {:else if kind === 'xy_origin'}
    <svg viewBox="0 0 420 200" role="img" aria-label="Comparaison origine XY : coin du brut ou butée fixe">
      <title>Origine XY : coin avant-gauche du brut vs butée fixe</title>
      <!-- Gauche : coin du brut -->
      <rect x="16" y="28" width="180" height="148" rx="4" class="panel-box" />
      <text x="106" y="18" text-anchor="middle" class="lbl-strong">A · Coin avant-gauche du brut</text>
      <rect x="34" y="44" width="144" height="114" class="solid-table" />
      <rect x="64" y="64" width="94" height="72" class="solid-stock" />
      <text x="111" y="103" text-anchor="middle" class="lbl-muted">Brut</text>
      <circle cx="64" cy="136" r="6" class="mark-work" />
      <text x="74" y="150" class="lbl-work">W0 (X0, Y0)</text>
      <rect x="30" y="154" width="8" height="8" class="mark-m0" />
      <text x="42" y="162" class="lbl-muted">M0</text>

      <!-- Droite : butée fixe -->
      <rect x="224" y="28" width="180" height="148" rx="4" class="panel-box" />
      <text x="314" y="18" text-anchor="middle" class="lbl-strong">B · Butée fixe d’atelier</text>
      <rect x="242" y="44" width="144" height="114" class="solid-table" />
      <!-- Équerre de butée -->
      <path d="M254 58 L254 146 L362 146" class="fence" />
      <rect x="256" y="72" width="92" height="72" class="solid-stock" />
      <text x="302" y="111" text-anchor="middle" class="lbl-muted">Brut calé</text>
      <circle cx="256" cy="144" r="6" class="mark-work" />
      <text x="266" y="156" class="lbl-work">W0 répétable</text>
    </svg>
  {:else if kind === 'z_reference'}
    <svg viewBox="0 0 420 205" role="img" aria-label="Comparaison Z0 sur dessus du brut ou sur plateau martyr">
      <title>Référence Z0 : dessus du brut vs plateau martyr</title>
      <!-- Option 1 : Dessus du brut -->
      <rect
        x="14"
        y="24"
        width="186"
        height="168"
        rx="4"
        class="panel-box"
        class:box-active={activeZSurface === 'stock_top' && !zMismatch}
        class:box-mismatch={activeZSurface === 'stock_top' && zMismatch}
      />
      <text x="107" y="16" text-anchor="middle" class="lbl-strong">Dessus du brut (StockTop)</text>
      <!-- Martyr + brut -->
      <rect x="30" y="140" width="154" height="18" class="solid-table" />
      <rect x="44" y="96" width="126" height="44" class="solid-stock" />
      <text x="107" y="122" text-anchor="middle" class="lbl-muted">Brut (ex. 10–19 mm)</text>
      <text x="107" y="153" text-anchor="middle" class="lbl-muted">Plateau / martyr</text>
      <!-- Ligne Z = 0 -->
      <line x1="26" y1="96" x2="188" y2="96" class="z0-line" />
      <text x="32" y="90" class="lbl-work">Z = 0 ici</text>
      <!-- Fraise -->
      <path d="M103 44 L111 44 L109 94 L105 94 Z" class="solid-tool" />
      <text x="107" y="178" text-anchor="middle" class="lbl-muted">Usinage en Z négatif (ex. -10 mm)</text>

      <!-- Option 2 : Plateau / martyr -->
      <rect
        x="220"
        y="24"
        width="186"
        height="168"
        rx="4"
        class="panel-box"
        class:box-active={activeZSurface === 'spoilboard' && !zMismatch}
        class:box-mismatch={activeZSurface === 'spoilboard' && zMismatch}
      />
      <text x="313" y="16" text-anchor="middle" class="lbl-strong">Plateau / martyr (Spoilboard)</text>
      <!-- Martyr + brut -->
      <rect x="236" y="140" width="154" height="18" class="solid-table" />
      <rect x="250" y="96" width="126" height="44" class="solid-stock" />
      <text x="313" y="122" text-anchor="middle" class="lbl-muted">Brut (ex. 18 mm)</text>
      <text x="313" y="153" text-anchor="middle" class="lbl-muted">Plateau / martyr</text>
      <!-- Ligne Z = 0 -->
      <line x1="232" y1="140" x2="394" y2="140" class="z0-line" />
      <text x="238" y="135" class="lbl-work">Z = 0 ici</text>
      <!-- Fraise -->
      <path d="M309 44 L317 44 L315 138 L311 138 Z" class="solid-tool" />
      <text x="313" y="178" text-anchor="middle" class="lbl-muted">Usinage en Z positif (ex. +18 → 0)</text>
    </svg>
  {:else}
    <svg viewBox="0 0 420 190" role="img" aria-label="Processus de palpage Z avec platine 3,2 mm">
      <title>Mise en place et palpage avec la platine Z de 3,2 mm (IN1)</title>
      <!-- Surface -->
      <rect x="26" y="138" width="368" height="22" rx="2" class="solid-table" />
      <text x="210" y="153" text-anchor="middle" class="lbl-muted">
        Surface choisie : {activeZSurface === 'spoilboard' ? 'Plateau / martyr (Z = 0)' : 'Dessus du brut (Z = 0)'}
      </text>
      <!-- Platine 3.2 mm -->
      <rect x="148" y="124" width="124" height="14" rx="2" class="plate" />
      <text x="210" y="134" text-anchor="middle" class="lbl-plate">Platine Z · 3,2 mm (IN1)</text>
      <!-- Broche & fraise -->
      <rect x="190" y="24" width="40" height="44" rx="3" class="solid-spindle" />
      <path d="M206 68 L214 68 L212 118 L208 118 Z" class="solid-tool" />
      <!-- Pince crocodile -->
      <path d="M230 56 C272 56 278 130 272 130" class="wire" />
      <text x="282" y="64" class="lbl-strong">1. Pince sur la fraise</text>
      <text x="282" y="96" class="lbl-strong">2. Platine à plat</text>
      <text x="32" y="56" class="lbl-work">3. Descente lente Z</text>
      <text x="32" y="72" class="lbl-muted">Contact IN1 → Z = +3,2 mm</text>
      <text x="32" y="88" class="lbl-muted">puis remontée sécurité</text>
      <!-- Flèche descente -->
      <line x1="172" y1="62" x2="172" y2="114" class="arrow-accent" />
      <path d="M167 106 L172 116 L177 106" class="arrow-head" />
    </svg>
  {/if}
</figure>

<style>
  .diagram {
    margin: 0;
    padding: var(--s2);
    background: var(--canvas-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  svg {
    display: block;
    width: 100%;
    height: auto;
  }

  .panel-box {
    fill: var(--bg-panel);
    stroke: var(--border);
    stroke-width: 1.2;
  }

  .panel-box.box-active {
    stroke: var(--success);
    stroke-width: 2;
  }

  .panel-box.box-mismatch {
    stroke: var(--danger);
    stroke-width: 2;
  }

  .solid-table {
    fill: var(--canvas-table);
    stroke: var(--border-strong);
    stroke-width: 1.3;
  }

  .solid-stock {
    fill: var(--canvas-stock);
    stroke: var(--canvas-stock-border);
    stroke-width: 1.4;
  }

  .solid-spindle {
    fill: var(--bg-elevated);
    stroke: var(--border-strong);
    stroke-width: 1.4;
  }

  .solid-tool {
    fill: var(--accent);
  }

  .plate {
    fill: var(--warning-tint);
    stroke: var(--warning);
    stroke-width: 1.5;
  }

  .fence {
    fill: none;
    stroke: var(--warning);
    stroke-width: 3;
    stroke-linecap: square;
  }

  .wire {
    fill: none;
    stroke: var(--warning);
    stroke-width: 1.6;
    stroke-dasharray: 4 3;
  }

  .dim {
    stroke: var(--canvas-axis);
    stroke-width: 1.2;
  }

  .arrow-accent {
    stroke: var(--accent);
    stroke-width: 1.8;
  }

  .arrow-head {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .z0-line {
    stroke: var(--origin-work);
    stroke-width: 2;
    stroke-dasharray: 5 3;
  }

  .mark-ok {
    fill: var(--success-tint);
    stroke: var(--success);
    stroke-width: 1.8;
  }

  .mark-m0 {
    fill: var(--bg-panel);
    stroke: var(--origin-machine);
    stroke-width: 1.6;
  }

  .mark-work {
    fill: var(--info-tint);
    stroke: var(--origin-work);
    stroke-width: 2;
  }

  .lbl-strong {
    fill: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    font-family: var(--font);
  }

  .lbl-muted {
    fill: var(--text-secondary);
    font-size: 10px;
    font-family: var(--font);
  }

  .lbl-dim {
    fill: var(--text-secondary);
    font-size: 10.5px;
    font-weight: 600;
    font-family: var(--font);
  }

  .lbl-ok {
    fill: var(--success);
    font-size: 10px;
    font-weight: 600;
    font-family: var(--font);
  }

  .lbl-work {
    fill: var(--origin-work);
    font-size: 10.5px;
    font-weight: 700;
    font-family: var(--font);
  }

  .lbl-warn {
    fill: var(--warning);
    font-size: 10.5px;
    font-weight: 600;
    font-family: var(--font);
  }

  .lbl-plate {
    fill: var(--warning);
    font-size: 9.5px;
    font-weight: 700;
    font-family: var(--font);
  }
</style>
