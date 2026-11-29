/** A CNC gantry: slotted bed, two rails, a bridge and a spindle with a collet.
 * The pointer positions the bridge and carriage on a fixed bed plane.
 * Only the carriage answers; the rigid frame stays planted. No live telemetry.
 */
const {
  Cam, clamp, facing, fit, prism, proj, rings, unproj, spring, stepS,
  circ, mk, open, pointer, put, register, disposer, solid,
} = HL;

function mount({ stage, svg, read }, value) {
  const bag = disposer(), C = Cam(45, 0.5, 1.48);
  fit(C, [[-84, -65, -5], [84, -65, -5], [-84, 65, -5], [84, 65, -5],
    [-80, -38, 76], [80, 38, 76]], 200, 161);
  const P = proj(C), front = facing(C), root = mk("g", {}, svg);
  const bridge = spring(10), carriage = spring(-20);
  let reach = value, over = null, drawnX = NaN, drawnY = NaN;

  function block(parent, x0, y0, x1, y1, z0, z1, radius = 3) {
    const [ring, inner] = rings(x0, y0, x1, y1, radius, 0.8);
    const el = solid(parent);
    put(el, prism(P, front, ring, inner, z0, z1));
    return el;
  }
  block(root, -84, -65, 84, 65, -5, 3, 7);
  const slots = mk("g", {}, root);
  for (const x of [-54, -27, 0, 27, 54]) {
    mk("path", { d: open([P(x, -56, 3), P(x, 56, 3)]), class: "lo nf" }, slots);
  }
  block(root, -79, -61, -68, 61, 3, 10);
  block(root, 68, -61, 79, 61, 3, 10);

  const moving = mk("g", {}, root);
  const backFoot = solid(moving), backPost = solid(moving);
  const beam = solid(moving), head = solid(moving);
  const bit = solid(moving), collet = solid(moving), spindle = solid(moving);
  const cap = solid(moving), frontPost = solid(moving), frontFoot = solid(moving);
  function box(el, x0, y0, x1, y1, z0, z1, r = 3) {
    const [ring, inner] = rings(x0, y0, x1, y1, r, 0.8);
    put(el, prism(P, front, ring, inner, z0, z1));
  }
  function round(el, x, y, r, z0, z1) {
    const ring = circ(r, 40).map(p => ({ ...p, u: p.u + x, v: p.v + y }));
    const inner = circ(Math.max(0.5, r - 0.7), 40).map(p => ({ ...p, u: p.u + x, v: p.v + y }));
    put(el, prism(P, front, ring, inner, z0, z1));
  }
  function draw() {
    const x = carriage.x, y = bridge.x;
    if (x === drawnX && y === drawnY) return;
    drawnX = x; drawnY = y;
    box(backFoot, -81, y - 11, -65, y + 11, 10, 15);
    box(backPost, -78, y - 7, -68, y + 7, 15, 66);
    box(beam, -78, y - 7, 78, y + 7, 61, 74, 4);
    box(head, x - 11, y + 5, x + 11, y + 22, 46, 66);
    round(bit, x, y + 21, 1.3, 10, 21);
    round(collet, x, y + 21, 4, 20, 28);
    round(spindle, x, y + 21, 7, 28, 57);
    round(cap, x, y + 21, 5.5, 57, 63);
    box(frontPost, 68, y - 7, 78, y + 7, 15, 66);
    box(frontFoot, 65, y - 11, 81, y + 11, 10, 15);
    spindle.sil.classList.add("hi");
  }

  const loop = register(stage, dt => {
    const a = stepS(bridge, dt), b = stepS(carriage, dt);
    draw();
    return a || b;
  });
  bag.add(loop.unregister);
  function target() {
    carriage.t = over ? clamp(over[0], -46, 46) * reach : -20;
    bridge.t = over ? clamp(over[1] - 21, -32, 32) * reach : 10;
    read.textContent = over ? "broche" : "rest";
    loop.wake();
  }
  bag.add(pointer(stage, {
    move: p => {
      const q = unproj(C, p[0], p[1], 3);
      over = Math.abs(q[0]) <= 105 && Math.abs(q[1]) <= 95 ? q : null;
      target();
    },
    leave: () => { over = null; target(); },
  }));
  bag.add(() => svg.replaceChildren());
  draw(); read.textContent = "rest";
  return { set: v => { reach = v; target(); }, destroy: bag.dispose };
}

hairline({
  name: "gantry",
  means: "Un portique CNC : le pointeur déplace le pont et sa broche au-dessus du plateau.",
  rules: [1, 3, 5, 8, 9],
  range: [0.3, 0.65, 1],
  tour: [[158, 184], [244, 184], [212, 211], null],
  mount,
});
