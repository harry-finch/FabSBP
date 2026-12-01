<script lang="ts">
  // Canevas trajectoire vectoriel (SVG) respectant les jetons app.css dans les
  // deux thèmes. Représente l'enveloppe réelle ShopBot PRS 96×48 (2438×1219 mm),
  // le zéro machine M0, l'origine travail W0, le brut tr9.sbp (567×449 mm),
  // le trajet exécuté vs restant, et le marqueur outil (plein = mesuré,
  // creux en pointillés = estimé par le plan).
  import { mock } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';

  // Conversion mm machine -> repère SVG (table 2438×1219 mm mappée dans 960×480).
  const sx = (mmX: number) => 40 + (mmX / 2438.4) * 880;
  const sy = (mmY: number) => 460 - (mmY / 1219.2) * 420;

  const toolSvgX = $derived(sx(mock.machineX));
  const toolSvgY = $derived(sy(mock.machineY));
  const originSvgX = sx(mock.originOffsetX);
  const originSvgY = sy(mock.originOffsetY);
</script>

<div class="canvas-wrap">
  <div class="canvas-head">
    <span class="ctitle">{t('canvas.title')}</span>
    <div class="legend">
      <span class="leg"><i class="sw done"></i>{t('canvas.done')}</span>
      <span class="leg"><i class="sw planned"></i>{t('canvas.planned')}</span>
      <span class="leg"><i class="sw rapid"></i>{t('canvas.rapid')}</span>
      <span class="leg"><i class="sw m0"></i>{t('canvas.machineZero')}</span>
      <span class="leg"><i class="sw w0"></i>{t('canvas.workZero')}</span>
    </div>
  </div>

  <div class="stage">
    <svg viewBox="0 0 960 500" role="img" aria-label={t('canvas.title')}>
      <title>{t('canvas.title')}</title>
      <!-- Plateau ShopBot PRS 2438.4 × 1219.2 mm -->
      <rect x="40" y="40" width="880" height="420" rx="3" class="table-rect" />

      <!-- Grille 200 mm -->
      {#each [200, 400, 600, 800, 1000, 1200, 1400, 1600, 1800, 2000, 2200] as gx (gx)}
        <line x1={sx(gx)} y1="40" x2={sx(gx)} y2="460" class="grid-line" />
      {/each}
      {#each [200, 400, 600, 800, 1000] as gy (gy)}
        <line x1="40" y1={sy(gy)} x2="920" y2={sy(gy)} class="grid-line" />
      {/each}

      <!-- Axes machine X / Y -->
      <line x1="40" y1="460" x2="920" y2="460" class="axis-line" />
      <line x1="40" y1="460" x2="40" y2="40" class="axis-line" />
      <text x="905" y="478" class="axis-lbl">+X</text>
      <text x="20" y="54" class="axis-lbl">+Y</text>
      <text x="770" y="60" class="table-lbl">{t('canvas.tableLabel')}</text>

      <!-- Brut tr9.sbp (567 × 449 mm posé à W0 = 180, 140 mm) -->
      <rect
        x={originSvgX}
        y={sy(mock.originOffsetY + 449)}
        width={(567 / 2438.4) * 880}
        height={(449 / 1219.2) * 420}
        class="stock-rect"
      />
      <text x={originSvgX + 6} y={sy(mock.originOffsetY + 449) - 6} class="stock-lbl">
        {t('canvas.stockLabel')}
      </text>

      <!-- Rapide depuis W0 vers entrée de coupe -->
      <path
        d={`M ${originSvgX} ${originSvgY} L ${sx(mock.originOffsetX + 45)} ${sy(mock.originOffsetY + 42)}`}
        class="path-rapid"
      />

      <!-- Trajet exécuté (vert) -->
      <path
        d={`M ${sx(mock.originOffsetX + 45)} ${sy(mock.originOffsetY + 42)}
            L ${sx(mock.originOffsetX + 520)} ${sy(mock.originOffsetY + 42)}
            Q ${sx(mock.originOffsetX + 545)} ${sy(mock.originOffsetY + 42)} ${sx(mock.originOffsetX + 545)} ${sy(mock.originOffsetY + 80)}
            L ${sx(mock.originOffsetX + 545)} ${sy(mock.originOffsetY + 370)}
            Q ${sx(mock.originOffsetX + 545)} ${sy(mock.originOffsetY + 410)} ${sx(mock.originOffsetX + 495)} ${sy(mock.originOffsetY + 410)}
            L ${toolSvgX} ${toolSvgY}`}
        class="path-done"
      />

      <!-- Trajet restant (bleu-gris) -->
      <path
        d={`M ${toolSvgX} ${toolSvgY}
            L ${sx(mock.originOffsetX + 90)} ${sy(mock.originOffsetY + 410)}
            Q ${sx(mock.originOffsetX + 45)} ${sy(mock.originOffsetY + 410)} ${sx(mock.originOffsetX + 45)} ${sy(mock.originOffsetY + 365)}
            L ${sx(mock.originOffsetX + 45)} ${sy(mock.originOffsetY + 42)}`}
        class="path-planned"
      />

      <!-- Zéro Machine M0 (fins de course XY) -->
      <g transform={`translate(40, 460)`}>
        <rect x="-5" y="-5" width="10" height="10" class="mark-m0" />
        <text x="10" y="18" class="mark-lbl-m0">M0</text>
      </g>

      <!-- Origine Travail W0 -->
      <g transform={`translate(${originSvgX}, ${originSvgY})`}>
        <circle r="5.5" class="mark-w0" />
        <line x1="-9" y1="0" x2="9" y2="0" class="mark-w0-cross" />
        <line x1="0" y1="-9" x2="0" y2="9" class="mark-w0-cross" />
        <text x="10" y="14" class="mark-lbl-w0">W0</text>
      </g>

      <!-- Position outil : distinction explicite mesurée (plein) vs estimée (creux pointillé) -->
      <g transform={`translate(${toolSvgX}, ${toolSvgY})`}>
        {#if mock.telemetryMode === 'measured'}
          <circle r="11" class="tool-halo-measured" />
          <circle r="5.5" class="tool-dot-measured" />
        {:else}
          <circle r="11" class="tool-ring-estimated" />
          <circle r="3" class="tool-dot-estimated" />
        {/if}
      </g>
    </svg>
  </div>
</div>

<style>
  .canvas-wrap {
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 0;
    height: 100%;
    background: var(--canvas-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    overflow: hidden;
  }

  .canvas-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s3);
    padding: 6px var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
  }

  .ctitle {
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .legend {
    display: flex;
    align-items: center;
    gap: var(--s3);
    flex-wrap: wrap;
  }

  .leg {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .sw {
    display: inline-block;
    width: 12px;
    height: 3px;
    border-radius: 2px;
  }

  .sw.done { background: var(--path-done); }
  .sw.planned { background: var(--path-planned); }
  .sw.rapid {
    background: transparent;
    border-top: 2px dashed var(--path-rapid);
    height: 0;
  }
  .sw.m0 {
    width: 8px;
    height: 8px;
    background: var(--origin-machine);
  }
  .sw.w0 {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--origin-work);
  }

  .stage {
    display: grid;
    place-items: center;
    min-height: 0;
    padding: var(--s2);
  }

  svg {
    width: 100%;
    height: 100%;
    max-height: 100%;
  }

  .table-rect {
    fill: var(--canvas-table);
    stroke: var(--border-strong);
    stroke-width: 1.5;
  }

  .grid-line {
    stroke: var(--canvas-grid);
    stroke-width: 1;
  }

  .axis-line {
    stroke: var(--canvas-axis);
    stroke-width: 1.5;
  }

  .axis-lbl,
  .table-lbl {
    fill: var(--text-muted);
    font-size: 11px;
    font-family: var(--font);
  }

  .stock-rect {
    fill: var(--canvas-stock);
    stroke: var(--canvas-stock-border);
    stroke-width: 1.5;
  }

  .stock-lbl {
    fill: var(--accent-text);
    font-size: 11px;
    font-weight: 500;
    font-family: var(--font);
  }

  .path-rapid {
    fill: none;
    stroke: var(--path-rapid);
    stroke-width: 1.6;
    stroke-dasharray: 5 4;
  }

  .path-done {
    fill: none;
    stroke: var(--path-done);
    stroke-width: 2.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .path-planned {
    fill: none;
    stroke: var(--path-planned);
    stroke-width: 2.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .mark-m0 {
    fill: var(--bg-panel);
    stroke: var(--origin-machine);
    stroke-width: 2;
  }

  .mark-lbl-m0 {
    fill: var(--origin-machine);
    font-size: 11px;
    font-weight: 700;
  }

  .mark-w0 {
    fill: none;
    stroke: var(--origin-work);
    stroke-width: 2;
  }

  .mark-w0-cross {
    stroke: var(--origin-work);
    stroke-width: 1.4;
  }

  .mark-lbl-w0 {
    fill: var(--origin-work);
    font-size: 11px;
    font-weight: 700;
  }

  .tool-halo-measured {
    fill: var(--accent-tint);
    stroke: var(--tool-measured);
    stroke-width: 1.5;
  }

  .tool-dot-measured {
    fill: var(--tool-measured);
  }

  .tool-ring-estimated {
    fill: none;
    stroke: var(--tool-estimated);
    stroke-width: 2.2;
    stroke-dasharray: 4 3;
  }

  .tool-dot-estimated {
    fill: var(--tool-estimated);
  }
</style>
