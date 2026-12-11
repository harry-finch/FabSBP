import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { setImmediate } from 'node:timers/promises';
import { runInNewContext } from 'node:vm';
import test from 'node:test';

const shell = await readFile(new URL('../../crates/fabsbp-daemon/src/remote_mobile_html.rs', import.meta.url), 'utf8');
const script = shell.match(/<script>([\s\S]*?)<\/script>/)[1];

class Element extends EventTarget {
  constructor() {
    super();
    const classes = new Set();
    this.classList = {
      add: (name) => classes.add(name),
      remove: (name) => classes.delete(name),
      toggle: (name, on) => on ? classes.add(name) : classes.delete(name),
    };
  }
  appendChild() {}
  setPointerCapture() {}
  getAttribute(name) { return name === 'data-axis' ? 'X' : '1'; }
  emit(type) { this.dispatchEvent(new Event(type, { cancelable: true })); }
}

// Run the exact script served by the daemon. Only the DOM, clock and HTTP transport are simulated.
async function openMobile() {
  const elements = new Map([...shell.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => [id, new Element()]));
  const get = (id) => {
    assert.ok(elements.has(id), 'Missing mobile element ' + id);
    return elements.get(id);
  };
  const button = new Element();
  const window = new Element();
  const timers = new Map();
  const calls = [];
  let tick = 0;
  let time = 10;
  const state = {
    connected: true, lifecycle: 'idle', locale: 'fr', display_units: 'mm', active_controller: 'desktop',
    control_epoch: 1, telemetry_age_ms: 0, active_probe_id: null, probe_context_hash: 'ctx',
    z_plate_enabled: true, target_z_surface: 'stock_top', expected_job_z_surface: 'stock_top',
    machine_pos_mm: { x: 0, y: 0, z: 0 }, work_pos_mm: { x: 0, y: 0, z: 0 },
  };
  let nextState;
  let nextRenew;
  const response = (data) => ({ ok: true, status: 200, json: async () => data, headers: new Headers() });
  const fetch = async (path, options) => {
    calls.push({ path, ...options });
    if (path === '/api/state') {
      if (nextState) {
        const delay = nextState;
        nextState = undefined;
        return response(await delay);
      }
      return response({ ...state });
    }
    if (path === '/api/jog/hold/renew' && nextRenew) {
      const delayed = nextRenew;
      nextRenew = undefined;
      return delayed;
    }
    if (path === '/api/auth/login') return response({ csrf_token: 'test-csrf' });
    if (path === '/api/probe-z') return response({ probe_id: 42 });
    return response({ lease_id: 8 });
  };
  runInNewContext(script, {
    document: Object.assign(new Element(), {
      documentElement: {}, getElementById: get, createElement: () => new Element(),
      querySelectorAll: (selector) => selector === '.jog-pad' ? [button] : [],
    }),
    window, navigator: { platform: 'test' }, crypto: webcrypto, fetch,
    performance: { now: () => time },
    setInterval(fn, ms) { timers.set(++tick, { fn, ms }); return tick; },
    clearInterval(id) { timers.delete(id); },
  });
  get('login-form').emit('submit');
  await setImmediate();
  assert.ok(timers.size >= 2, 'mobile cockpit is open');
  return {
    button, window, get, state, calls,
    requests: (path) => calls.filter((c) => c.path === path),
    async timer(ms) {
      const t = [...timers.values()].find((x) => x.ms === ms);
      assert.ok(t, 'expected a timer of ' + ms + ' ms');
      await t.fn();
    },
    delayState(promise) { nextState = promise; },
    delayRenew(promise) { nextRenew = promise; },
    advance(ms) { time += ms; },
  };
}

test('first held jog survives the old desktop status and ends exactly once on takeover', async () => {
  const m = await openMobile();
  m.get('mode-hold-btn').emit('click');
  m.button.emit('pointerdown');
  await setImmediate();
  await m.timer(100);
  await m.timer(120);
  assert.equal(m.requests('/api/jog/hold/start')[0].headers['X-FabSBP-Control-Epoch'], '1');
  assert.equal(m.requests('/api/jog/hold/renew').length, 1);
  assert.equal(m.requests('/api/jog/hold/stop').length, 0);
  m.state.control_epoch++;
  await m.timer(250);
  m.button.emit('pointerup');
  assert.equal(m.requests('/api/jog/hold/stop').length, 1);
  assert.equal(m.requests('/api/job/stop').length, 0);
});

test('out-of-order polls and old hardware readings cannot re-enable jog; Stop stays accessible', async () => {
  const m = await openMobile();
  const older = { ...m.state };
  let release;
  m.delayState(new Promise((resolve) => { release = resolve; }));
  const pending = m.timer(250);
  m.state.telemetry_age_ms = 1600;
  await m.timer(250);
  release(older);
  await pending;
  assert.equal(m.button.disabled, true);
  m.button.emit('pointerdown');
  assert.equal(m.requests('/api/jog/step').length, 0);
  m.get('stop-btn').emit('click');
  assert.equal(m.requests('/api/job/stop').length, 1);
  await setImmediate();
  m.state.telemetry_age_ms = 100;
  await m.timer(250);
  assert.equal(m.button.disabled, false);
  m.advance(1450);
  await m.timer(100);
  assert.equal(m.button.disabled, true);
});

test('probe confirmation expires on takeover and losing visibility cancels only the admitted probe', async () => {
  const m = await openMobile();
  function confirm() {
    m.get('chk-plate').checked = m.get('chk-clip').checked = true;
    m.get('obs-stock-btn').emit('click');
    m.get('confirm-probe-btn').emit('click');
  }
  m.get('open-probe-btn').emit('click');
  m.state.control_epoch++;
  await m.timer(250);
  confirm();
  assert.equal(m.requests('/api/probe-z').length, 0);
  m.get('open-probe-btn').emit('click');
  m.state.active_probe_id = 42;
  confirm();
  await setImmediate();
  const ticket = JSON.parse(m.requests('/api/probe-z')[0].body).request_nonce;
  m.window.emit('pagehide');
  m.window.emit('blur');
  const cancels = m.requests('/api/probe-z/cancel');
  assert.equal(cancels.length, 1);
  assert.equal(JSON.parse(cancels[0].body).request_nonce, ticket);
  assert.equal(m.requests('/api/job/stop').length, 0);
});

test('a late refusal for a released hold leaves the next gesture alone', async () => {
  const m = await openMobile();
  m.get('mode-hold-btn').emit('click');
  m.button.emit('pointerdown');
  await setImmediate();
  let refuse;
  m.delayRenew(new Promise((resolve) => { refuse = resolve; }));
  const firstRenew = m.timer(120);
  m.button.emit('pointerup');
  m.button.emit('pointerdown');
  await setImmediate();
  refuse({ ok: false, status: 409, json: async () => ({}) });
  await firstRenew;
  assert.equal(m.requests('/api/jog/hold/stop').length, 1);
  m.button.emit('pointerup');
  assert.equal(m.requests('/api/jog/hold/stop').length, 2);
});
