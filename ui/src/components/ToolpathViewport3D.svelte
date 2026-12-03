<script lang="ts">
  // Prévisualisation 3D filaire WebGL (Three.js) — M9.4 (R-030).
  // Strictement isolée dans la WebView UI (zéro dépendance graphique côté Rust).
  // Repère CNC Z-haut : X=[0, 600], Y=[0, 1200], Z=[0, 152.4] mm.
  // Affiche le plateau martyr (Z=0), le volume translucide du brut selon
  // StockTop vs Spoilboard, le plan SafeZ, les 4 couches GPU (done, planned,
  // rapid, hors-limites/sous-martyr en rouge) et le cône outil temps réel.
  import { onMount } from 'svelte';
  import * as THREE from 'three';
  import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
  import { mock, TABLE_X_MM, TABLE_Y_MM } from '../lib/mockMachine.svelte';
  import { theme } from '../lib/theme.svelte';
  import { AlertTriangle, Crosshair, Eye, Layers } from '@lucide/svelte';

  let { onFallback2d }: { onFallback2d?: () => void } = $props();

  type CameraPreset = 'iso' | 'top' | 'front' | 'side';

  let hostEl = $state<HTMLDivElement | null>(null);
  let webglError = $state<string | null>(null);
  let showStock = $state(true);
  let showRapids = $state(true);
  let activePreset = $state<CameraPreset>('iso');
  let outOfBoundsCount = $state(0);
  let belowSpoilboardCount = $state(0);

  // Références Three.js non réactives (zéro surcharge proxy Svelte sur les objets WebGL).
  let renderer: THREE.WebGLRenderer | null = null;
  let scene: THREE.Scene | null = null;
  let camera: THREE.PerspectiveCamera | null = null;
  let controls: OrbitControls | null = null;
  let rafId = 0;

  let bedMesh: THREE.Mesh | null = null;
  let bedBorder: THREE.LineLoop | null = null;
  let gridLines: THREE.LineSegments | null = null;
  let stockMesh: THREE.Mesh | null = null;
  let stockEdges: THREE.LineSegments | null = null;
  let safeZLoop: THREE.LineLoop | null = null;
  let workOriginGroup: THREE.Group | null = null;
  let toolGroup: THREE.Group | null = null;
  let toolSolidMesh: THREE.Mesh | null = null;
  let toolWireMesh: THREE.Mesh | null = null;

  let lineDone: THREE.LineSegments | null = null;
  let linePlanned: THREE.LineSegments | null = null;
  let lineRapid: THREE.LineSegments | null = null;
  let lineOob: THREE.LineSegments | null = null;
  let lastGeometryKey = '';
  let lastFramedFile = '';
  let dispToolX = Number.NaN;
  let dispToolY = Number.NaN;
  let dispToolZ = Number.NaN;
  let lastAnimMs = 0;

  function themeColors(dark: boolean) {
    return dark
      ? {
          bg: 0x0b0f14,
          bed: 0x111822,
          bedBorder: 0x334155,
          grid: 0x1e293b,
          stockFill: 0x38bdf8,
          stockEdge: 0x38bdf8,
          done: 0x22c55e,
          planned: 0x38bdf8,
          rapid: 0x64748b,
          oob: 0xef4444,
          safeZ: 0x0ea5e9,
          tool: 0xf59e0b,
        }
      : {
          bg: 0xf1f5f9,
          bed: 0xffffff,
          bedBorder: 0x94a3b8,
          grid: 0xe2e8f0,
          stockFill: 0x0284c7,
          stockEdge: 0x0284c7,
          done: 0x16a34a,
          planned: 0x0284c7,
          rapid: 0x94a3b8,
          oob: 0xdc2626,
          safeZ: 0x0284c7,
          tool: 0xd97706,
        };
  }

  function currentZWorkOffset(): number {
    const thickness = mock.loadedJob?.thicknessMm ?? 18;
    return mock.establishedZSurface === 'stock_top' ? thickness : 0;
  }

  function buildBedAndAxes(targetScene: THREE.Scene, dark: boolean) {
    const c = themeColors(dark);

    // Plateau martyr 600 × 1200 mm à Z = 0
    const bedGeo = new THREE.PlaneGeometry(TABLE_X_MM, TABLE_Y_MM);
    const bedMat = new THREE.MeshBasicMaterial({
      color: c.bed,
      side: THREE.DoubleSide,
    });
    bedMesh = new THREE.Mesh(bedGeo, bedMat);
    bedMesh.position.set(TABLE_X_MM / 2, TABLE_Y_MM / 2, -0.2);
    targetScene.add(bedMesh);

    // Bordure du plateau
    const borderPts = [
      new THREE.Vector3(0, 0, 0),
      new THREE.Vector3(TABLE_X_MM, 0, 0),
      new THREE.Vector3(TABLE_X_MM, TABLE_Y_MM, 0),
      new THREE.Vector3(0, TABLE_Y_MM, 0),
    ];
    bedBorder = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints(borderPts),
      new THREE.LineBasicMaterial({ color: c.bedBorder }),
    );
    targetScene.add(bedBorder);

    // Grille tous les 100 mm
    const gridPos: number[] = [];
    for (let x = 100; x < TABLE_X_MM; x += 100) {
      gridPos.push(x, 0, 0.05, x, TABLE_Y_MM, 0.05);
    }
    for (let y = 100; y < TABLE_Y_MM; y += 100) {
      gridPos.push(0, y, 0.05, TABLE_X_MM, y, 0.05);
    }
    const gridGeo = new THREE.BufferGeometry();
    gridGeo.setAttribute('position', new THREE.Float32BufferAttribute(gridPos, 3));
    gridLines = new THREE.LineSegments(gridGeo, new THREE.LineBasicMaterial({ color: c.grid }));
    targetScene.add(gridLines);

    // Trièdre machine M0 à (0, 0, 0) : +X rouge-corail, +Y vert, +Z bleu ciel
    const axisLen = 120;
    const addAxis = (to: THREE.Vector3, color: number) => {
      const g = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0.2), to]);
      targetScene.add(new THREE.Line(g, new THREE.LineBasicMaterial({ color })));
    };
    addAxis(new THREE.Vector3(axisLen, 0, 0.2), 0xf97316);
    addAxis(new THREE.Vector3(0, axisLen, 0.2), 0x22c55e);
    addAxis(new THREE.Vector3(0, 0, axisLen), 0x38bdf8);

    // Marqueur M0 carré
    const m0Geo = new THREE.BoxGeometry(16, 16, 2);
    const m0Mesh = new THREE.Mesh(m0Geo, new THREE.MeshBasicMaterial({ color: 0xf97316 }));
    m0Mesh.position.set(0, 0, 1);
    targetScene.add(m0Mesh);

    // Marqueur origine travail W0 (croix + anneau)
    workOriginGroup = new THREE.Group();
    const w0Mat = new THREE.LineBasicMaterial({ color: 0x38bdf8 });
    const crossGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(-18, 0, 0.5),
      new THREE.Vector3(18, 0, 0.5),
      new THREE.Vector3(0, -18, 0.5),
      new THREE.Vector3(0, 18, 0.5),
      new THREE.Vector3(0, 0, 0),
      new THREE.Vector3(0, 0, 32),
    ]);
    workOriginGroup.add(new THREE.LineSegments(crossGeo, w0Mat));
    targetScene.add(workOriginGroup);

    // Volume du brut translucide (redimensionné dynamiquement)
    const stockGeo = new THREE.BoxGeometry(1, 1, 1);
    stockMesh = new THREE.Mesh(
      stockGeo,
      new THREE.MeshBasicMaterial({
        color: c.stockFill,
        transparent: true,
        opacity: 0.11,
        depthWrite: false,
      }),
    );
    stockEdges = new THREE.LineSegments(
      new THREE.EdgesGeometry(stockGeo),
      new THREE.LineBasicMaterial({ color: c.stockEdge, transparent: true, opacity: 0.45 }),
    );
    targetScene.add(stockMesh);
    targetScene.add(stockEdges);

    // Cadre plan SafeZ
    const safePts = [
      new THREE.Vector3(0, 0, 0),
      new THREE.Vector3(1, 0, 0),
      new THREE.Vector3(1, 1, 0),
      new THREE.Vector3(0, 1, 0),
    ];
    safeZLoop = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints(safePts),
      new THREE.LineBasicMaterial({ color: c.safeZ, transparent: true, opacity: 0.45 }),
    );
    targetScene.add(safeZLoop);

    // Cône outil 3D (pointe en bas à z=0 local, corps vers +Z)
    toolGroup = new THREE.Group();
    const coneGeo = new THREE.ConeGeometry(8, 36, 16);
    coneGeo.rotateX(-Math.PI / 2); // pointe vers -Z
    coneGeo.translate(0, 0, 18); // pointe exactement à z=0
    toolSolidMesh = new THREE.Mesh(
      coneGeo,
      new THREE.MeshBasicMaterial({ color: c.tool }),
    );
    toolWireMesh = new THREE.Mesh(
      coneGeo.clone(),
      new THREE.MeshBasicMaterial({ color: c.tool, wireframe: true }),
    );
    toolGroup.add(toolSolidMesh);
    toolGroup.add(toolWireMesh);
    targetScene.add(toolGroup);

    // 4 couches GPU LineSegments (1 seul draw-call par classe)
    lineDone = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: c.done }),
    );
    linePlanned = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: c.planned }),
    );
    lineRapid = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: c.rapid, transparent: true, opacity: 0.55 }),
    );
    lineOob = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: c.oob }),
    );
    lineDone.frustumCulled = false;
    linePlanned.frustumCulled = false;
    lineRapid.frustumCulled = false;
    lineOob.frustumCulled = false;
    toolGroup.frustumCulled = false;
    targetScene.add(lineRapid);
    targetScene.add(linePlanned);
    targetScene.add(lineDone);
    targetScene.add(lineOob);
  }

  function updateLineBuffer(obj: THREE.LineSegments | null, coords: number[]) {
    if (!obj) return;
    obj.geometry.dispose();
    const geo = new THREE.BufferGeometry();
    if (coords.length > 0) {
      geo.setAttribute('position', new THREE.Float32BufferAttribute(coords, 3));
      geo.computeBoundingSphere();
      obj.visible = true;
    } else {
      obj.visible = false;
    }
    obj.geometry = geo;
  }

  function syncToolPose(nowMs = performance.now()) {
    const zOff = currentZWorkOffset();
    if (workOriginGroup) {
      workOriginGroup.position.set(mock.originOffsetX, mock.originOffsetY, zOff);
    }
    if (toolGroup && toolSolidMesh && toolWireMesh) {
      const targetX = mock.machineX;
      const targetY = mock.machineY;
      const targetZ = Math.max(-40, zOff + mock.workZ);
      const dt = lastAnimMs > 0 ? Math.min(0.1, Math.max(0.001, (nowMs - lastAnimMs) / 1000)) : 0.016;
      lastAnimMs = nowMs;

      if (!Number.isFinite(dispToolX) || Math.hypot(targetX - dispToolX, targetY - dispToolY, targetZ - dispToolZ) > 80) {
        dispToolX = targetX;
        dispToolY = targetY;
        dispToolZ = targetZ;
      } else {
        const alpha = 1 - Math.exp(-16 * dt);
        dispToolX += (targetX - dispToolX) * alpha;
        dispToolY += (targetY - dispToolY) * alpha;
        dispToolZ += (targetZ - dispToolZ) * alpha;
      }

      toolGroup.position.set(dispToolX, dispToolY, dispToolZ);
      const measured = mock.telemetryMode === 'measured';
      toolSolidMesh.visible = measured;
      toolWireMesh.visible = !measured;
    }
  }

  function syncSceneData(force = false) {
    if (!scene) return;
    syncToolPose();

    const ox = mock.originOffsetX;
    const oy = mock.originOffsetY;
    const zOff = currentZWorkOffset();
    const preview = mock.livePreview;
    const job = mock.loadedJob;
    const doneIdx = mock.completedEventIndex;
    const fileKey = preview?.source_file ?? job?.name ?? 'none';
    const geomKey = `${fileKey}|${preview?.segments.length ?? 0}|${ox.toFixed(2)}|${oy.toFixed(2)}|${zOff.toFixed(2)}|${doneIdx}|${showStock ? 1 : 0}|${showRapids ? 1 : 0}`;
    if (!force && geomKey === lastGeometryKey) {
      return;
    }
    lastGeometryKey = geomKey;

    if (fileKey !== lastFramedFile && camera && controls) {
      lastFramedFile = fileKey;
      setCameraPreset(activePreset);
    }

    // Volume du brut + plan SafeZ
    const hasStock = showStock && job !== null;
    if (stockMesh && stockEdges && safeZLoop) {
      stockMesh.visible = hasStock;
      stockEdges.visible = hasStock;
      safeZLoop.visible = job !== null;
      if (job) {
        const minX = preview ? ox + preview.bounds_min_mm[0] : ox;
        const maxX = preview ? ox + preview.bounds_max_mm[0] : ox + job.sizeXMm;
        const minY = preview ? oy + preview.bounds_min_mm[1] : oy;
        const maxY = preview ? oy + preview.bounds_max_mm[1] : oy + job.sizeYMm;
        const sx = Math.max(10, maxX - minX);
        const sy = Math.max(10, maxY - minY);
        const sz = Math.max(1, job.thicknessMm);
        const cx = (minX + maxX) / 2;
        const cy = (minY + maxY) / 2;
        stockMesh.scale.set(sx, sy, sz);
        stockMesh.position.set(cx, cy, sz / 2);
        stockEdges.scale.set(sx, sy, sz);
        stockEdges.position.set(cx, cy, sz / 2);

        const safeZHeight = zOff + job.safeZMm;
        safeZLoop.scale.set(sx, sy, 1);
        safeZLoop.position.set(minX, minY, safeZHeight);
      }
    }

    // Reconstruction des 4 buffers GPU de trajectoire
    const doneCoords: number[] = [];
    const plannedCoords: number[] = [];
    const rapidCoords: number[] = [];
    const oobCoords: number[] = [];
    let oobCnt = 0;
    let spoilCnt = 0;

    if (preview && preview.segments.length > 0) {
      for (const seg of preview.segments) {
        const x0 = ox + seg.x0;
        const y0 = oy + seg.y0;
        const z0 = zOff + seg.z0;
        const x1 = ox + seg.x1;
        const y1 = oy + seg.y1;
        const z1 = zOff + seg.z1;

        const xyOut =
          x0 < -0.01 ||
          x0 > TABLE_X_MM + 0.01 ||
          x1 < -0.01 ||
          x1 > TABLE_X_MM + 0.01 ||
          y0 < -0.01 ||
          y0 > TABLE_Y_MM + 0.01 ||
          y1 < -0.01 ||
          y1 > TABLE_Y_MM + 0.01;
        const zBelow = z0 < -1.01 || z1 < -1.01;

        if (xyOut || zBelow) {
          oobCoords.push(x0, y0, z0, x1, y1, z1);
          if (xyOut) oobCnt += 1;
          if (zBelow) spoilCnt += 1;
        } else if (seg.is_rapid) {
          if (showRapids) rapidCoords.push(x0, y0, z0, x1, y1, z1);
        } else if (seg.event_index < doneIdx) {
          doneCoords.push(x0, y0, z0, x1, y1, z1);
        } else {
          plannedCoords.push(x0, y0, z0, x1, y1, z1);
        }
      }
    } else if (job) {
      // Fallback léger en mode navigateur hors Tauri (sans segments réels compilés)
      const x1 = ox + job.sizeXMm * 0.12;
      const x2 = ox + job.sizeXMm * 0.88;
      const y1 = oy + job.sizeYMm * 0.12;
      const y2 = oy + job.sizeYMm * 0.88;
      const zCut = zOff + (job.declaredZSurface === 'spoilboard' ? 2 : -4);
      const zSafe = zOff + job.safeZMm;
      if (showRapids) {
        rapidCoords.push(ox, oy, zSafe, x1, y1, zSafe, x1, y1, zSafe, x1, y1, zCut);
      }
      plannedCoords.push(
        x1, y1, zCut, x2, y1, zCut,
        x2, y1, zCut, x2, y2, zCut,
        x2, y2, zCut, x1, y2, zCut,
        x1, y2, zCut, x1, y1, zCut,
      );
    }

    outOfBoundsCount = oobCnt;
    belowSpoilboardCount = spoilCnt;
    updateLineBuffer(lineDone, doneCoords);
    updateLineBuffer(linePlanned, plannedCoords);
    updateLineBuffer(lineRapid, rapidCoords);
    updateLineBuffer(lineOob, oobCoords);
  }

  function applyTheme(dark: boolean) {
    if (!scene) return;
    const c = themeColors(dark);
    scene.background = new THREE.Color(c.bg);
    if (bedMesh) (bedMesh.material as THREE.MeshBasicMaterial).color.setHex(c.bed);
    if (bedBorder) (bedBorder.material as THREE.LineBasicMaterial).color.setHex(c.bedBorder);
    if (gridLines) (gridLines.material as THREE.LineBasicMaterial).color.setHex(c.grid);
    if (stockMesh) (stockMesh.material as THREE.MeshBasicMaterial).color.setHex(c.stockFill);
    if (stockEdges) (stockEdges.material as THREE.LineBasicMaterial).color.setHex(c.stockEdge);
    if (safeZLoop) (safeZLoop.material as THREE.LineBasicMaterial).color.setHex(c.safeZ);
    if (lineDone) (lineDone.material as THREE.LineBasicMaterial).color.setHex(c.done);
    if (linePlanned) (linePlanned.material as THREE.LineBasicMaterial).color.setHex(c.planned);
    if (lineRapid) (lineRapid.material as THREE.LineBasicMaterial).color.setHex(c.rapid);
    if (lineOob) (lineOob.material as THREE.LineBasicMaterial).color.setHex(c.oob);
    if (toolSolidMesh) (toolSolidMesh.material as THREE.MeshBasicMaterial).color.setHex(c.tool);
    if (toolWireMesh) (toolWireMesh.material as THREE.MeshBasicMaterial).color.setHex(c.tool);
  }

  export function setCameraPreset(preset: CameraPreset) {
    activePreset = preset;
    if (!camera || !controls) return;
    const ox = mock.originOffsetX;
    const oy = mock.originOffsetY;
    const preview = mock.livePreview;
    const job = mock.loadedJob;

    const cx = preview
      ? ox + (preview.bounds_min_mm[0] + preview.bounds_max_mm[0]) / 2
      : job
        ? ox + job.sizeXMm / 2
        : TABLE_X_MM / 2;
    const cy = preview
      ? oy + (preview.bounds_min_mm[1] + preview.bounds_max_mm[1]) / 2
      : job
        ? oy + job.sizeYMm / 2
        : TABLE_Y_MM / 2;
    const span = job ? Math.max(job.sizeXMm, job.sizeYMm, 260) : 1000;
    const dist = Math.max(420, span * 1.45);
    const cz = Math.max(10, currentZWorkOffset() / 2);

    controls.target.set(cx, cy, cz);
    if (preset === 'iso') {
      camera.position.set(cx + dist * 0.65, cy - dist * 0.72, cz + dist * 0.58);
    } else if (preset === 'top') {
      camera.position.set(cx, cy - 0.5, cz + dist * 1.15);
    } else if (preset === 'front') {
      camera.position.set(cx, cy - dist, cz + dist * 0.14);
    } else {
      camera.position.set(cx + dist, cy, cz + dist * 0.14);
    }
    camera.lookAt(controls.target);
    controls.update();
  }

  onMount(() => {
    const container = hostEl;
    if (!container) return;

    try {
      const dark = theme.applied === 'dark';
      scene = new THREE.Scene();
      scene.background = new THREE.Color(themeColors(dark).bg);

      const width = Math.max(1, container.clientWidth);
      const height = Math.max(1, container.clientHeight);
      camera = new THREE.PerspectiveCamera(42, width / height, 1, 8000);
      camera.up.set(0, 0, 1);

      renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' });
      renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
      renderer.setSize(width, height);
      renderer.domElement.style.display = 'block';
      container.appendChild(renderer.domElement);

      controls = new OrbitControls(camera, renderer.domElement);
      controls.enableDamping = true;
      controls.dampingFactor = 0.08;
      controls.maxDistance = 4000;
      controls.minDistance = 60;

      buildBedAndAxes(scene, dark);
      lastFramedFile = mock.livePreview?.source_file ?? mock.loadedJob?.name ?? 'none';
      syncSceneData(true);
      setCameraPreset('iso');

      const ro = new ResizeObserver(() => {
        if (!container || !renderer || !camera) return;
        const w = Math.max(1, container.clientWidth);
        const h = Math.max(1, container.clientHeight);
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
        renderer.setSize(w, h);
      });
      ro.observe(container);

      const animate = (nowMs: number) => {
        rafId = requestAnimationFrame(animate);
        syncToolPose(nowMs);
        syncSceneData(false);
        controls?.update();
        if (renderer && scene && camera) {
          renderer.render(scene, camera);
        }
      };
      rafId = requestAnimationFrame(animate);

      return () => {
        cancelAnimationFrame(rafId);
        ro.disconnect();
        controls?.dispose();
        scene?.traverse((obj) => {
          if (obj instanceof THREE.Mesh || obj instanceof THREE.Line || obj instanceof THREE.LineSegments) {
            obj.geometry?.dispose();
            if (Array.isArray(obj.material)) {
              for (const m of obj.material) m.dispose();
            } else {
              obj.material?.dispose();
            }
          }
        });
        renderer?.dispose();
        if (renderer?.domElement.parentNode === container) {
          container.removeChild(renderer.domElement);
        }
        renderer = null;
        scene = null;
        camera = null;
        controls = null;
      };
    } catch (err) {
      webglError = err instanceof Error ? err.message : 'WebGL indisponible dans cet environnement';
      return () => {};
    }
  });

  // Synchronisation réactive vers la scène WebGL (Svelte 5 : uniquement pour piloter la lib externe Three.js).
  $effect(() => {
    const dark = theme.applied === 'dark';
    applyTheme(dark);
  });

  $effect(() => {
    void mock.livePreview;
    void mock.loadedJob;
    void mock.originOffsetX;
    void mock.originOffsetY;
    void mock.establishedZSurface;
    void mock.machineX;
    void mock.machineY;
    void mock.workZ;
    void mock.completedEventIndex;
    void mock.telemetryMode;
    void showStock;
    void showRapids;
    syncSceneData();
  });
</script>

<div class="vp3d">
  {#if webglError}
    <div class="fallback" role="alert">
      <AlertTriangle size={18} />
      <div>
        <strong>Vue 3D WebGL indisponible</strong>
        <p>{webglError}</p>
      </div>
      {#if onFallback2d}
        <button class="btn primary" type="button" onclick={onFallback2d}>Revenir en vue 2D</button>
      {/if}
    </div>
  {:else}
    <div class="stage3d" bind:this={hostEl} aria-label="Prévisualisation 3D des trajectoires CNC"></div>

    <!-- Barre flottante sobre de caméras rapides et calques Z -->
    <div class="hud top-left">
      <div class="seg" role="group" aria-label="Caméras 3D">
        {#each [['iso', 'Iso'], ['top', 'Dessus'], ['front', 'Face XZ'], ['side', 'Côté YZ']] as [id, label] (id)}
          <button
            type="button"
            class:on={activePreset === id}
            onclick={() => setCameraPreset(id as CameraPreset)}
          >
            {label}
          </button>
        {/each}
      </div>
      <button class="btn hud-btn" type="button" onclick={() => setCameraPreset(activePreset)}>
        <Crosshair size={12} />Recadrer
      </button>
    </div>

    <div class="hud top-right">
      <button
        class="btn hud-btn"
        class:active={showStock}
        type="button"
        onclick={() => (showStock = !showStock)}
      >
        <Layers size={12} />Brut
      </button>
      <button
        class="btn hud-btn"
        class:active={showRapids}
        type="button"
        onclick={() => (showRapids = !showRapids)}
      >
        <Eye size={12} />Rapides
      </button>
    </div>

    <div class="hud bottom-left">
      <span class="hint">Glisser : orbite · Clic droit : déplacer · Molette : zoom</span>
      {#if outOfBoundsCount > 0 || belowSpoilboardCount > 0}
        <span class="warn-pill">
          <AlertTriangle size={11} />
          {#if outOfBoundsCount > 0}Hors plateau ({outOfBoundsCount}){/if}
          {#if outOfBoundsCount > 0 && belowSpoilboardCount > 0} · {/if}
          {#if belowSpoilboardCount > 0}Sous martyr Z&lt;-1mm ({belowSpoilboardCount}){/if}
        </span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .vp3d {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  .stage3d {
    width: 100%;
    height: 100%;
    cursor: grab;
  }

  .stage3d:active {
    cursor: grabbing;
  }

  .hud {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 6px;
    z-index: 10;
  }

  .top-left {
    top: 8px;
    left: 8px;
  }

  .top-right {
    top: 8px;
    right: 8px;
  }

  .bottom-left {
    bottom: 8px;
    left: 8px;
    flex-wrap: wrap;
  }

  .seg {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    backdrop-filter: blur(6px);
  }

  .seg button {
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-xs);
    font-weight: 500;
    padding: 3px 7px;
  }

  .seg button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .hud-btn {
    height: 24px;
    padding: 0 8px;
    font-size: var(--fs-xs);
    background: var(--bg-panel);
    border: 1px solid var(--border);
  }

  .hud-btn.active {
    border-color: var(--accent);
    color: var(--accent-text);
  }

  .hint {
    padding: 3px 8px;
    border-radius: var(--radius);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .warn-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    border-radius: var(--radius);
    background: var(--danger-tint);
    border: 1px solid var(--danger-border);
    color: var(--danger);
    font-size: var(--fs-xs);
    font-weight: 600;
  }

  .fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--s3);
    height: 100%;
    padding: var(--s4);
    color: var(--text-secondary);
  }

  .fallback p {
    margin: 4px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
</style>
