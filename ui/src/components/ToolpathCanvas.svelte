<script lang="ts">
  // Canevas trajectoire vectoriel (SVG) respectant les dimensions réelles du
  // plateau atelier : X = 600 mm × Y = 1200 mm (ratio portrait 1:2).
  // Affiche les bornes réelles des fichiers atelier (tr9.sbp, contour-1.sbp,
  // trophee.sbp), M0 vs W0, indicateur Z0 (Brut vs Plateau) et marqueur outil.
  import { mock, TABLE_X_MM, TABLE_Y_MM } from '../lib/mockMachine.svelte';
  import { t } from '../lib/i18n.svelte';

  let viewMode = $state<'2d' | '3d'>('2d');

  // Plateau X=600 × Y=1200 mm mappé proprement dans un viewBox portrait 440×680.
  const X0 = 60;
  const Y_TOP = 32;
  const W = 310;
  const H = 620;

  const sx = (mmX: number) => X0 + (mmX / TABLE_X_MM) * W;
  const sy = (mmY: number) => Y_TOP + H - (mmY / TABLE_Y_MM) * H;

  const toolSvgX = $derived(sx(mock.machineX));
  const toolSvgY = $derived(sy(mock.machineY));
  const originSvgX = $derived(sx(mock.originOffsetX));
  const originSvgY = $derived(sy(mock.originOffsetY));

  const job = $derived(mock.loadedJob);
  const preview = $derived(mock.livePreview);
  const stockW = $derived(job ? (job.sizeXMm / TABLE_X_MM) * W : 0);
  const stockH = $derived(job ? (job.sizeYMm / TABLE_Y_MM) * H : 0);
  const stockLeftX = $derived(
    preview ? sx(mock.originOffsetX + preview.bounds_min_mm[0]) : originSvgX,
  );
  const stockTopY = $derived(
    preview
      ? sy(mock.originOffsetY + preview.bounds_max_mm[1])
      : job
        ? sy(mock.originOffsetY + job.sizeYMm)
        : originSvgY,
  );

  // Calcule les 4 couches SVG réelles depuis le `ExecutionPlan` compilé (M9.2),
  // translatées à l'origine travail active avec détection immédiate hors plateau.
  const realPaths = $derived.by(() => {
    if (!preview || preview.segments.length === 0) return null;
    const ox = mock.originOffsetX;
    const oy = mock.originOffsetY;
    const doneIdx = mock.completedEventIndex;
    const rapids: string[] = [];
    const done: string[] = [];
    const planned: string[] = [];
    const oob: string[] = [];

    for (const seg of preview.segments) {
      const mx0 = ox + seg.x0;
      const my0 = oy + seg.y0;
      const mx1 = ox + seg.x1;
      const my1 = oy + seg.y1;
      const cmd = `M${sx(mx0).toFixed(1)} ${sy(my0).toFixed(1)}L${sx(mx1).toFixed(1)} ${sy(my1).toFixed(1)}`;
      const isOut =
        mx0 < -0.01 ||
        mx0 > TABLE_X_MM + 0.01 ||
        mx1 < -0.01 ||
        mx1 > TABLE_X_MM + 0.01 ||
        my0 < -0.01 ||
        my0 > TABLE_Y_MM + 0.01 ||
        my1 < -0.01 ||
        my1 > TABLE_Y_MM + 0.01;

      if (isOut) {
        oob.push(cmd);
      } else if (seg.is_rapid) {
        rapids.push(cmd);
      } else if (seg.event_index < doneIdx) {
        done.push(cmd);
      } else {
        planned.push(cmd);
      }
    }

    return {
      rapidD: rapids.join(''),
      doneD: done.join(''),
      plannedD: planned.join(''),
      oobD: oob.join(''),
      hasOob: oob.length > 0,
    };
  });
</script>

<div class="canvas-wrap">
  <div class="canvas-head">
    <div class="head-left">
      <span class="ctitle">{t('canvas.title')}</span>
      <div class="view-toggle" role="radiogroup" aria-label="Mode de vue 2D ou 3D">
        <button
          type="button"
          class="vt-btn"
          class:active={viewMode === '2d'}
          role="radio"
          aria-checked={viewMode === '2d'}
          onclick={() => (viewMode = '2d')}
        >
          2D
        </button>
        <button
          type="button"
          class="vt-btn"
          class:active={viewMode === '3d'}
          role="radio"
          aria-checked={viewMode === '3d'}
          onclick={() => (viewMode = '3d')}
        >
          3D
        </button>
      </div>
    </div>
    <div class="legend">
      <span class="leg"><i class="sw done"></i>{t('canvas.done')}</span>
      <span class="leg"><i class="sw planned"></i>{t('canvas.planned')}</span>
      <span class="leg"><i class="sw rapid"></i>{t('canvas.rapid')}</span>
      <span class="leg"><i class="sw m0"></i>{t('canvas.machineZero')}</span>
      <span class="leg"><i class="sw w0"></i>{t('canvas.workZero')}</span>
    </div>
  </div>

  <div class="stage" class:stage-3d={viewMode === '3d'}>
    {#if viewMode === '3d'}
      {#await import('./ToolpathViewport3D.svelte')}
        <div class="loading-3d">Chargement de la vue 3D…</div>
      {:then { default: ToolpathViewport3D }}
        <ToolpathViewport3D onFallback2d={() => (viewMode = '2d')} />
      {:catch}
        <div class="loading-3d">
          <span>Impossible de charger la vue 3D.</span>
          <button type="button" class="vt-btn active" onclick={() => (viewMode = '2d')}>Revenir en 2D</button>
        </div>
      {/await}
    {:else}
    <svg viewBox="0 0 440 684" role="img" aria-label={t('canvas.title')}>
      <title>{t('canvas.title')}</title>

      <!-- Plateau réel 600 × 1200 mm -->
      <rect x={X0} y={Y_TOP} width={W} height={H} rx="3" class="table-rect" />

      <!-- Grille tous les 100 mm -->
      {#each [100, 200, 300, 400, 500] as gx (gx)}
        <line x1={sx(gx)} y1={Y_TOP} x2={sx(gx)} y2={Y_TOP + H} class="grid-line" />
        <text x={sx(gx)} y={Y_TOP + H + 15} text-anchor="middle" class="tick-lbl">{gx}</text>
      {/each}
      {#each [200, 400, 600, 800, 1000] as gy (gy)}
        <line x1={X0} y1={sy(gy)} x2={X0 + W} y2={sy(gy)} class="grid-line" />
        <text x={X0 - 8} y={sy(gy) + 3} text-anchor="end" class="tick-lbl">{gy}</text>
      {/each}

      <!-- Axes machine X / Y -->
      <line x1={X0} y1={Y_TOP + H} x2={X0 + W} y2={Y_TOP + H} class="axis-line" />
      <line x1={X0} y1={Y_TOP + H} x2={X0} y2={Y_TOP} class="axis-line" />
      <text x={X0 + W + 8} y={Y_TOP + H + 4} class="axis-lbl">+X 600</text>
      <text x={X0 - 4} y={Y_TOP - 10} class="axis-lbl">+Y 1200 mm</text>

      {#if job}
        <!-- Emprise réelle du fichier chargé -->
        <rect
          x={stockLeftX}
          y={stockTopY}
          width={stockW}
          height={stockH}
          class="stock-rect"
          class:oob={mock.envelopeOutOfBounds || (realPaths?.hasOob ?? false)}
        />
        <text x={Math.max(X0 + 4, stockLeftX + 5)} y={Math.max(Y_TOP + 14, stockTopY - 6)} class="stock-lbl">
          {job.name} ({job.sizeXMm} × {job.sizeYMm} × {job.thicknessMm} mm)
        </text>

        {#if realPaths}
          {#if realPaths.rapidD}
            <path d={realPaths.rapidD} class="path-rapid" />
          {/if}
          {#if realPaths.plannedD}
            <path d={realPaths.plannedD} class="path-planned" />
          {/if}
          {#if realPaths.doneD}
            <path d={realPaths.doneD} class="path-done" />
          {/if}
          {#if realPaths.oobD}
            <path d={realPaths.oobD} class="path-oob" />
          {/if}
        {:else}
          <!-- Maquette navigateur hors Tauri : trajet illustratif -->
          <path
            d={`M ${originSvgX} ${originSvgY} L ${sx(mock.originOffsetX + job.sizeXMm * 0.12)} ${sy(mock.originOffsetY + job.sizeYMm * 0.12)}`}
            class="path-rapid"
          />
          {#if mock.progressPct > 0}
            <path
              d={`M ${sx(mock.originOffsetX + job.sizeXMm * 0.12)} ${sy(mock.originOffsetY + job.sizeYMm * 0.12)}
                  L ${sx(mock.originOffsetX + job.sizeXMm * 0.88)} ${sy(mock.originOffsetY + job.sizeYMm * 0.12)}
                  L ${sx(mock.originOffsetX + job.sizeXMm * 0.88)} ${sy(mock.originOffsetY + job.sizeYMm * 0.86)}
                  L ${toolSvgX} ${toolSvgY}`}
              class="path-done"
            />
          {/if}
          <path
            d={`M ${mock.progressPct > 0 ? toolSvgX : sx(mock.originOffsetX + job.sizeXMm * 0.12)}
                ${mock.progressPct > 0 ? toolSvgY : sy(mock.originOffsetY + job.sizeYMm * 0.12)}
                L ${sx(mock.originOffsetX + job.sizeXMm * 0.12)} ${sy(mock.originOffsetY + job.sizeYMm * 0.86)}
                L ${sx(mock.originOffsetX + job.sizeXMm * 0.12)} ${sy(mock.originOffsetY + job.sizeYMm * 0.12)}`}
            class="path-planned"
          />
        {/if}
      {/if}

      <!-- Zéro Machine M0 (IN2/IN3) -->
      <g transform={`translate(${X0}, ${Y_TOP + H})`}>
        <rect x="-5" y="-5" width="10" height="10" class="mark-m0" />
        <text x="-28" y="4" class="mark-lbl-m0">M0</text>
      </g>

      <!-- Origine Travail W0 -->
      <g transform={`translate(${originSvgX}, ${originSvgY})`}>
        <circle r="5.5" class="mark-w0" />
        <line x1="-9" y1="0" x2="9" y2="0" class="mark-w0-cross" />
        <line x1="0" y1="-9" x2="0" y2="9" class="mark-w0-cross" />
        <text x="9" y="13" class="mark-lbl-w0">W0</text>
      </g>

      <!-- Position outil : mesurée (plein) vs estimée (creux pointillé) -->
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
    {/if}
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
    gap: var(--s2);
    padding: 6px var(--s3);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
  }

  .head-left {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
  }

  .ctitle {
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .view-toggle {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border-radius: var(--radius);
    background: var(--bg-inset);
    border: 1px solid var(--border);
    gap: 2px;
  }

  .vt-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 600;
    padding: 2px 8px;
    border-radius: calc(var(--radius) - 2px);
    cursor: pointer;
    line-height: 1.3;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .vt-btn:hover {
    color: var(--text-primary);
  }

  .vt-btn.active {
    background: var(--accent);
    color: #fff;
  }

  .legend {
    display: flex;
    align-items: center;
    gap: var(--s2);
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
    width: 11px;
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
    overflow: hidden;
  }

  .stage.stage-3d {
    display: block;
    padding: 0;
    height: 100%;
  }

  .loading-3d {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s2);
    font-size: var(--fs-sm);
    color: var(--text-secondary);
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
  .tick-lbl {
    fill: var(--text-muted);
    font-size: 10px;
    font-family: var(--font);
  }

  .stock-rect {
    fill: var(--canvas-stock);
    stroke: var(--canvas-stock-border);
    stroke-width: 1.5;
  }

  .stock-rect.oob {
    stroke: var(--danger);
    stroke-dasharray: 5 3;
  }

  .path-oob {
    fill: none;
    stroke: var(--danger);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .stock-lbl {
    fill: var(--accent-text);
    font-size: 10.5px;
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
    font-size: 10.5px;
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
    font-size: 10.5px;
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
